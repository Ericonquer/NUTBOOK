//! The installed Win32 app uses WinRT for display and a COM local server for clicks.
use std::{
    ffi::c_void,
    path::{Path, PathBuf},
    sync::Arc,
};

use windows::{
    core::{implement, Error, IUnknown, Interface, Ref, Result, BOOL, GUID, HSTRING, PCWSTR},
    Data::Xml::Dom::XmlDocument,
    Win32::{
        Foundation::{CLASS_E_NOAGGREGATION, E_POINTER, PROPERTYKEY},
        System::{
            Com::{
                CoCreateInstance, CoRegisterClassObject, CoRevokeClassObject, IClassFactory,
                IClassFactory_Impl, IPersistFile,
                StructuredStorage::{InitPropVariantFromCLSID, PropVariantClear},
                CLSCTX_INPROC_SERVER, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE, STGM_READWRITE,
            },
            Registry::{RegGetValueW, HKEY_CLASSES_ROOT, RRF_RT_REG_SZ},
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
        UI::{
            Notifications::{
                INotificationActivationCallback, INotificationActivationCallback_Impl,
                NOTIFICATION_USER_INPUT_DATA,
            },
            Shell::{
                IShellLinkW, PropertiesSystem::IPropertyStore,
                SetCurrentProcessExplicitAppUserModelID, ShellLink,
            },
        },
    },
    UI::Notifications::{NotificationSetting, ToastNotification, ToastNotificationManager},
};

pub const APP_ID: &str = "com.hayley.nutbook";
// Keep in sync with the NSIS AppUserModelId and LocalServer32 registration.
const ACTIVATOR: GUID = GUID::from_u128(0xc796f822_e283_4fbf_9749_6feb8ce848e3);
const TOAST_CLSID_PROPERTY: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 26,
};
const CLICK_PREFIX: &str = "nutbook-message:";

struct Apartment;

impl Apartment {
    fn init() -> Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

type Click = Arc<dyn Fn(String) + Send + Sync>;

#[implement(INotificationActivationCallback)]
struct Activator(Click);

impl INotificationActivationCallback_Impl for Activator_Impl {
    fn Activate(
        &self,
        app: &PCWSTR,
        arguments: &PCWSTR,
        _inputs: *const NOTIFICATION_USER_INPUT_DATA,
        _count: u32,
    ) -> Result<()> {
        if !app.is_null() && !arguments.is_null() {
            let app = unsafe { app.to_string() }.unwrap_or_default();
            let argument = unsafe { arguments.to_string() }.unwrap_or_default();
            if app == APP_ID {
                if let Some(id) = argument
                    .strip_prefix(CLICK_PREFIX)
                    .filter(|id| valid_id(id))
                {
                    (self.0)(id.to_owned());
                }
            }
        }
        Ok(())
    }
}

#[implement(IClassFactory)]
struct Factory(Click);

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        if object.is_null() || iid.is_null() {
            return Err(Error::from_hresult(E_POINTER));
        }
        unsafe { *object = std::ptr::null_mut() };
        if !outer.is_null() {
            return Err(Error::from_hresult(CLASS_E_NOAGGREGATION));
        }
        let callback: INotificationActivationCallback = Activator(self.0.clone()).into();
        unsafe { callback.query(iid, object).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

fn read_registration(key: PCWSTR, value: PCWSTR) -> Option<String> {
    let mut buffer = vec![0u16; 32_768];
    let mut bytes = std::mem::size_of_val(buffer.as_slice()) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if !result.is_ok() {
        return None;
    }
    let length = buffer.iter().position(|code| *code == 0)?;
    String::from_utf16(&buffer[..length]).ok()
}

pub fn installed() -> bool {
    let activator = read_registration(
        windows::core::w!("AppUserModelId\\com.hayley.nutbook"),
        windows::core::w!("CustomActivator"),
    );
    if !activator
        .is_some_and(|value| value.eq_ignore_ascii_case("{C796F822-E283-4FBF-9749-6FEB8CE848E3}"))
    {
        return false;
    }
    let server = read_registration(
        windows::core::w!("CLSID\\{C796F822-E283-4FBF-9749-6FEB8CE848E3}\\LocalServer32"),
        PCWSTR::null(),
    );
    server
        .as_deref()
        .and_then(|command| command.strip_prefix('"'))
        .and_then(|command| command.split_once('"'))
        .is_some_and(|(executable, arguments)| {
            arguments.trim() == "--toast-activation" && owns_executable(Path::new(executable))
        })
}

fn owns_executable(path: &Path) -> bool {
    path.canonicalize()
        .ok()
        .zip(
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.canonicalize().ok()),
        )
        .is_some_and(|(target, actual)| target == actual)
}

pub fn set_process_identity() {
    let _ =
        unsafe { SetCurrentProcessExplicitAppUserModelID(windows::core::w!("com.hayley.nutbook")) };
}

pub enum Command {
    Send {
        id: String,
        title: String,
        body: String,
    },
    Settings(std::sync::mpsc::Sender<Option<bool>>),
}

pub fn serve(commands: std::sync::mpsc::Receiver<Command>, click: Click) -> Result<()> {
    let _apartment = Apartment::init()?;
    let factory: IClassFactory = Factory(click).into();
    let cookie = unsafe {
        CoRegisterClassObject(
            &ACTIVATOR,
            &factory,
            CLSCTX_LOCAL_SERVER,
            REGCLS_MULTIPLEUSE,
        )?
    };
    while let Ok(command) = commands.recv() {
        match command {
            Command::Send { id, title, body } => {
                if let Err(error) = send(&id, &title, &body) {
                    eprintln!("NUTBOOK Windows notification: {error}");
                }
            }
            Command::Settings(reply) => {
                let enabled = notifier()
                    .and_then(|value| value.Setting())
                    .ok()
                    .map(|setting| setting == NotificationSetting::Enabled);
                let _ = reply.send(enabled);
            }
        }
    }
    unsafe { CoRevokeClassObject(cookie) }
}

fn notifier() -> Result<windows::UI::Notifications::ToastNotifier> {
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))
}

fn valid_id(id: &str) -> bool {
    if uuid::Uuid::parse_str(id).is_ok() {
        return true;
    }
    if let Some(job) = id.strip_prefix("html:") {
        return (1..=64).contains(&job.len())
            && job
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    }
    id.strip_prefix("nuts:")
        .and_then(|id| id.rsplit_once(':'))
        .is_some_and(|(issue, version)| {
            uuid::Uuid::parse_str(issue).is_ok()
                && version.parse::<u64>().is_ok_and(|value| value > 0)
        })
}

fn xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn send(id: &str, title: &str, body: &str) -> Result<()> {
    if !valid_id(id) {
        return Ok(());
    }
    let notifier = notifier()?;
    if notifier.Setting()? != NotificationSetting::Enabled {
        return Ok(());
    }
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!(
        "<toast launch=\"{CLICK_PREFIX}{id}\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        xml_text(title), xml_text(body)
    )))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    notifier.Show(&toast)
}

/// The NSIS helper is called only for the installed product shortcut.
pub fn configure_shortcut(path: &Path) -> Result<()> {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let _apartment = Apartment::init()?;
    let wide: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)? };
    let file: IPersistFile = link.cast()?;
    let properties: IPropertyStore = link.cast()?;
    unsafe {
        file.Load(PCWSTR(wide.as_ptr()), STGM_READWRITE)?;
        let mut target = vec![0u16; 32_768];
        link.GetPath(&mut target, std::ptr::null_mut(), 0)?;
        let length = target
            .iter()
            .position(|code| *code == 0)
            .unwrap_or(target.len());
        let target = PathBuf::from(std::ffi::OsString::from_wide(&target[..length]));
        if !owns_executable(&target) {
            return Err(Error::from_hresult(
                windows::Win32::Foundation::E_INVALIDARG,
            ));
        }
        let mut value = InitPropVariantFromCLSID(&ACTIVATOR)?;
        let set = properties.SetValue(&TOAST_CLSID_PROPERTY, &value);
        let _ = PropVariantClear(&mut value);
        set?;
        properties.Commit()?;
        file.Save(PCWSTR(wide.as_ptr()), true)
    }
}
