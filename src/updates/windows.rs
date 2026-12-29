//! Only a Store-signed installation may ask the Store about its own updates.
use super::{CHECK_TIMEOUT, Edition, Outcome, STORE_URL, github};
use std::time::{Duration, Instant};
use windows::{
    ApplicationModel::{Package, PackageSignatureKind},
    Foundation::Uri,
    Services::Store::StoreContext,
    Storage::Streams::DataReader,
    Web::Http::{
        Filters::{HttpBaseProtocolFilter, HttpCookieUsageBehavior},
        HttpClient, HttpCompletionOption,
    },
    Win32::{
        Foundation::{APPMODEL_ERROR_NO_PACKAGE, HWND},
        Storage::Packaging::Appx::GetCurrentPackageFullName,
        System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        UI::Shell::IInitializeWithWindow,
    },
    core::Interface,
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

pub(super) fn edition() -> Edition {
    let mut size = 0;
    // SAFETY: A size query with no output buffer. Only an explicit "no package"
    // authorizes a GitHub check. Never switch services on an identity error.
    if unsafe { GetCurrentPackageFullName(&mut size, None) } == APPMODEL_ERROR_NO_PACKAGE {
        Edition::Direct
    } else {
        Edition::MicrosoftStore
    }
}

pub(super) fn check(parent: Option<isize>) -> Result<Outcome, String> {
    // Dedicated worker thread, balanced even on errors; all COM objects drop first.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }
        .map_err(|_| "Could not initialize the Windows update check.")?;
    let _apartment = Apartment;
    if Edition::current() == Edition::Direct {
        let json = github_response().map_err(
            |_| "Couldn't read the latest GitHub release. Try again or open the release page.",
        )?;
        return github::evaluate(
            &json,
            &super::release_id(),
            "windows",
            std::env::consts::ARCH,
        );
    }
    query(parent).map_err(|e| {
        format!("Couldn't check Microsoft Store: {e}. Open the Store or try again later.")
    })
}

// Use Windows' built-in HTTPS stack. Read only bounded metadata on the worker,
// without cookies, credential prompts, redirects or executable downloads.
fn github_response() -> windows::core::Result<String> {
    use windows::core::{Error, HSTRING};
    let filter = HttpBaseProtocolFilter::new()?;
    filter.SetAllowAutoRedirect(false)?;
    filter.SetAllowUI(false)?;
    filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
    let client = HttpClient::Create(&filter)?;
    client
        .DefaultRequestHeaders()?
        .TryAppendWithoutValidation(&"User-Agent".into(), &"Bediz-update-check".into())?;
    let uri = Uri::CreateUri(&HSTRING::from(github::ENDPOINT))?;
    let deadline = Instant::now() + Duration::from_secs(20);
    // WinRT uses different result types for each operation.
    macro_rules! wait {
        ($call:expr) => {{
            let op = $call?;
            while op.Status()?.0 == 0 {
                if Instant::now() >= deadline {
                    let _ = op.Cancel();
                    return Err(Error::from_hresult(windows::Win32::Foundation::E_ABORT));
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            op.GetResults()?
        }};
    }
    let response =
        wait!(client.GetWithOptionAsync(&uri, HttpCompletionOption::ResponseHeadersRead));
    let stream = wait!(
        response
            .EnsureSuccessStatusCode()?
            .Content()?
            .ReadAsInputStreamAsync()
    );
    let reader = DataReader::CreateDataReader(&stream)?;
    const LIMIT: u32 = 256 * 1024;
    let length = wait!(reader.LoadAsync(LIMIT + 1));
    if length > LIMIT {
        return Err(Error::from_hresult(windows::Win32::Foundation::E_FAIL));
    }
    reader.ReadString(length).map(|s| s.to_string_lossy())
}

fn query(parent: Option<isize>) -> Result<Outcome, String> {
    let native = || -> windows::core::Result<_> {
        let package = Package::Current()?;
        if package.SignatureKind()? != PackageSignatureKind::Store || package.IsDevelopmentMode()? {
            return Ok(None);
        }
        let family = package.Id()?.FamilyName()?;
        let context = StoreContext::GetDefault()?;
        if let Some(parent) = parent {
            // SAFETY: The live application window owns any Store UI; no install is requested.
            unsafe {
                context
                    .cast::<IInitializeWithWindow>()?
                    .Initialize(HWND(parent as *mut _))?;
            }
        }
        Ok(Some((
            family,
            context.GetAppAndOptionalStorePackageUpdatesAsync()?,
        )))
    };
    let Some((family, operation)) = native().map_err(|e| e.to_string())? else {
        return Ok(Outcome::StoreInstallRequired);
    };
    let started = Instant::now();
    while operation.Status().map_err(|e| e.to_string())?.0 == 0 {
        if started.elapsed() >= CHECK_TIMEOUT - Duration::from_secs(2) {
            let _ = operation.Cancel();
            return Err("the service timed out".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let updates = operation.GetResults().map_err(|e| e.to_string())?;
    for update in updates {
        let id = update
            .Package()
            .and_then(|p| p.Id())
            .map_err(|e| e.to_string())?;
        if id.FamilyName().map_err(|e| e.to_string())? == family {
            return Ok(Outcome::Available {
                // Store's Package is the installed package, not a promised target version.
                id: format!("store:{}", super::release_id()),
                title: "An update is available in Microsoft Store".into(),
                notes: "Open Bediz in Microsoft Store to see the latest details and update.".into(),
                url: STORE_URL.into(),
            });
        }
    }
    Ok(Outcome::Current)
}
