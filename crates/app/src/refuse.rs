//! Refusing requests in WebView2.

use webview2_com::{Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler, take_pwstr};
use windows_core::{HSTRING, Interface, PWSTR, Result};

/// Asks `refuses(address, page, kind)` about everything the pages of a web view load.
pub fn refuse_requests(
    controller: &ICoreWebView2Controller,
    environment: &ICoreWebView2Environment,
    refuses: impl Fn(&str, &str, &str) -> bool + 'static,
) -> Result<()> {
    let environment = environment.clone();
    let everything = HSTRING::from("*");
    unsafe {
        let view = controller.CoreWebView2()?;
        // The newer call also covers the frames of other sites, where most ads are.
        match view.cast::<ICoreWebView2_22>() {
            Ok(view) => view.AddWebResourceRequestedFilterWithRequestSourceKinds(
                &everything, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?,
            Err(_) => view.AddWebResourceRequestedFilter(&everything, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?,
        }
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |view, request| {
            let (Some(view), Some(request)) = (view, request) else { return Ok(()) };
            let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
            request.ResourceContext(&mut context)?;
            let Some(kind) = kind(context) else { return Ok(()) };
            let (mut address, mut page) = (PWSTR::null(), PWSTR::null());
            request.Request()?.Uri(&mut address)?;
            view.Source(&mut page)?;
            if refuses(&take_pwstr(address), &take_pwstr(page), kind) {
                let nothing = environment.CreateWebResourceResponse(None, 403, &HSTRING::from("Blocked"), &HSTRING::new())?;
                request.SetResponse(&nothing)?;
            }
            Ok(())
        }));
        let mut token = 0;
        view.add_WebResourceRequested(&handler, &mut token)
    }
}

/// The filter lists' word for a request. Pages themselves are never refused: the user asked for them.
fn kind(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> Option<&'static str> {
    Some(match context {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => return None,
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        _ => "other",
    })
}
