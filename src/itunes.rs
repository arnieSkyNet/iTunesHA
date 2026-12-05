use std::ptr::null_mut;

use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT,
    DISPPARAMS, IDispatch,
};
use windows::Win32::System::Ole::{DISPID_PROPERTYPUT, GetActiveObject};
use windows::Win32::System::Variant::{VT_DISPATCH, VT_EMPTY, VT_NULL, VT_UNKNOWN};
use windows::core::{GUID, IUnknown, Interface, PCWSTR, VARIANT};

use crate::command::{Command, Transport};

const ITUNES_CLASS: GUID = GUID::from_u128(0xdc0c2640_1415_4644_875c_6f4d769839ba);
const NULL_IID: GUID = GUID::zeroed();
const LOCALE_USER_DEFAULT: u32 = 0x0400;

pub fn run(command: Command) -> Result<(), String> {
    let _apartment = Apartment::enter()?;
    let check_only = matches!(command, Command::CheckPlaylist(_));
    let app = if check_only {
        attach()?
    } else {
        // SAFETY: COM is initialised on this thread. The class provides IDispatch.
        unsafe { CoCreateInstance(&ITUNES_CLASS, None::<&IUnknown>, CLSCTX_LOCAL_SERVER) }
            .map_err(|error| com_error("Activate iTunes", error))?
    };
    match command {
        Command::Transport(action) => transport(&app, action),
        Command::PlayPlaylist(name) | Command::CheckPlaylist(name) => {
            let playlist = lookup_playlist(&app, &name)?;
            if check_only {
                println!("Playlist found: {name:?}");
                return Ok(());
            }
            dispatch(&playlist, "Reveal", DISPATCH_METHOD, None)?;
            dispatch(&playlist, "PlayFirstTrack", DISPATCH_METHOD, None)?;
            Ok(())
        }
        _ => unreachable!("Only COM commands reach the iTunes adapter"),
    }
}

struct Apartment;

impl Apartment {
    fn enter() -> Result<Self, String> {
        // SAFETY: The guard balances each successful call on this same thread.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(|error| com_error("Initialise COM", error))?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: This guard is created and dropped inside the synchronous COM call scope.
        unsafe { CoUninitialize() };
    }
}

fn attach() -> Result<IDispatch, String> {
    let mut object = None;
    // SAFETY: COM is initialised and object is a valid IUnknown out parameter.
    unsafe { GetActiveObject(&ITUNES_CLASS, None, &mut object) }
        .map_err(|error| com_error("Attach to running iTunes for playlist check", error))?;
    object
        .ok_or("Running iTunes did not return a COM object.")?
        .cast()
        .map_err(|error| com_error("Get iTunes IDispatch", error))
}

fn transport(app: &IDispatch, action: Transport) -> Result<(), String> {
    let method = match action {
        Transport::Play => "Play",
        Transport::TogglePlayback => "PlayPause",
        Transport::Next => "NextTrack",
        Transport::Previous => "PreviousTrack",
        Transport::ToggleShuffle => {
            let playlist = property_object(app, "CurrentPlaylist", None)?;
            let current = dispatch(&playlist, "Shuffle", DISPATCH_PROPERTYGET, None)?;
            let enabled = bool::try_from(&current)
                .map_err(|error| com_error("Read playlist Shuffle as Boolean", error))?;
            dispatch(
                &playlist,
                "Shuffle",
                DISPATCH_PROPERTYPUT,
                Some((!enabled).into()),
            )?;
            return Ok(());
        }
    };
    dispatch(app, method, DISPATCH_METHOD, None)?;
    Ok(())
}

fn lookup_playlist(app: &IDispatch, name: &str) -> Result<IDispatch, String> {
    let sources = property_object(app, "Sources", None)?;
    let library = property_object(&sources, "Item", Some(1_i32.into()))?;
    let playlists = property_object(&library, "Playlists", None)?;
    let value = dispatch(
        &playlists,
        "ItemByName",
        DISPATCH_PROPERTYGET,
        Some(name.into()),
    )?;
    optional_object(&value)?.ok_or_else(|| format!("Playlist not found: {name:?}"))
}

fn property_object(
    object: &IDispatch,
    member: &str,
    argument: Option<VARIANT>,
) -> Result<IDispatch, String> {
    let value = dispatch(object, member, DISPATCH_PROPERTYGET, argument)?;
    optional_object(&value)?.ok_or_else(|| format!("iTunes returned no object for {member}."))
}

fn optional_object(value: &VARIANT) -> Result<Option<IDispatch>, String> {
    // SAFETY: Read the value union only under its matching VARTYPE tag. The
    // variant owns the reference; clone or QueryInterface before it is dropped.
    unsafe {
        let data = &value.as_raw().Anonymous.Anonymous;
        match data.vt {
            tag if tag == VT_EMPTY.0 || tag == VT_NULL.0 => Ok(None),
            tag if tag == VT_DISPATCH.0 => {
                Ok(IDispatch::from_raw_borrowed(&data.Anonymous.pdispVal).cloned())
            }
            tag if tag == VT_UNKNOWN.0 => IUnknown::from_raw_borrowed(&data.Anonymous.punkVal)
                .map(Interface::cast)
                .transpose()
                .map_err(|error| com_error("Get returned object's IDispatch", error)),
            tag => Err(format!(
                "Expected an iTunes object, received COM variant type {tag}."
            )),
        }
    }
}

fn dispatch(
    object: &IDispatch,
    member: &str,
    flags: DISPATCH_FLAGS,
    mut argument: Option<VARIANT>,
) -> Result<VARIANT, String> {
    let name: Vec<u16> = member.encode_utf16().chain([0]).collect();
    let name = PCWSTR(name.as_ptr());
    let mut id = 0;
    let mut property_put = DISPID_PROPERTYPUT;
    let named_arg = flags == DISPATCH_PROPERTYPUT;
    let params = DISPPARAMS {
        rgvarg: argument
            .as_mut()
            .map_or(null_mut(), |value| value as *mut _),
        cArgs: u32::from(argument.is_some()),
        rgdispidNamedArgs: if named_arg {
            &mut property_put
        } else {
            null_mut()
        },
        cNamedArgs: u32::from(named_arg),
    };
    let mut result = VARIANT::default();
    // SAFETY: name is terminated and each pointer refers to storage that stays
    // valid through Invoke. The input and returned variants own their values.
    unsafe {
        object
            .GetIDsOfNames(&NULL_IID, &name, 1, LOCALE_USER_DEFAULT, &mut id)
            .map_err(|error| com_error(&format!("Resolve {member}"), error))?;
        object
            .Invoke(
                id,
                &NULL_IID,
                LOCALE_USER_DEFAULT,
                flags,
                &params,
                Some(&mut result),
                None,
                None,
            )
            .map_err(|error| com_error(&format!("Call {member}"), error))?;
    }
    Ok(result)
}

fn com_error(context: &str, error: windows::core::Error) -> String {
    format!(
        "{context}: {} (HRESULT 0x{:08X})",
        error.message(),
        error.code().0 as u32
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_result_is_a_missing_object() {
        assert!(optional_object(&VARIANT::default()).unwrap().is_none());
    }

    #[test]
    fn unexpected_scalar_is_not_a_missing_object() {
        assert!(optional_object(&VARIANT::from(true)).is_err());
    }

    #[test]
    fn object_variant_with_null_dispatch_is_missing() {
        let value = VARIANT::default();
        let mut raw = value.as_raw().to_owned();
        raw.Anonymous.Anonymous.vt = VT_DISPATCH.0;
        // SAFETY: The zeroed default payload is a null interface pointer.
        let value = unsafe { VARIANT::from_raw(raw) };
        assert!(optional_object(&value).unwrap().is_none());
    }
}
