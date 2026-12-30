//! Handlers CEF de chargement, focus, favicons, affichage et scripts favoris
//! extraits de `host.rs` pour maintenir une séparation nette des responsabilités.

use super::offscreen_host::valid_request_id;
use super::{
    STATE, activate_page, active, active_id, emit, emit_page_metadata, is_background_page,
    is_meaningful_page_ready_title, logical_page_id, mark_page_ready,
};
use crate::protocol::Event;
use cef::*;

wrap_load_handler! {
    pub struct PageLoading;
    impl LoadHandler {
        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: i32,
        ) {
            let (Some(browser), Some(frame)) = (browser, frame) else { return; };
            if frame.is_main() == 0 { return; }
            mark_page_ready(browser, true);
        }

        fn on_loading_state_change(
            &self,
            browser: Option<&mut Browser>,
            is_loading: i32,
            can_go_back: i32,
            can_go_forward: i32,
        ) {
            if let Some(browser) = browser {
                emit(Event::NavigationState {
                    page_id: logical_page_id(browser.identifier()),
                    is_loading: is_loading != 0,
                    can_go_back: can_go_back != 0,
                    can_go_forward: can_go_forward != 0,
                });
                if is_loading == 0
                    && browser.main_frame().is_some_and(|frame| {
                        let url = CefString::from(&frame.url()).to_string();
                        !url.is_empty() && url != "about:blank"
                    })
                {
                    mark_page_ready(browser, false);
                }
            }
        }
    }
}

wrap_focus_handler! {
    pub struct PageFocus;
    impl FocusHandler {
        fn on_set_focus(&self, browser: Option<&mut Browser>, _source: FocusSource) -> i32 {
            i32::from(browser.is_some_and(|browser| {
                is_background_page(logical_page_id(browser.identifier()))
            }))
        }
        fn on_got_focus(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let page_id = logical_page_id(browser.identifier());
            if active_id() != Some(page_id) && !is_background_page(page_id) {
                activate_page(page_id);
            }
        }
    }
}

/// Une page peut déclarer de nombreuses tailles; Chromium les ordonne déjà.
const MAX_FAVICON_CANDIDATES: usize = 3;

/// Télécharge la première icône, les suivantes servant de repli.
fn request_favicon(browser: &Browser, page_id: i32, generation: u64, mut candidates: Vec<String>) {
    if candidates.is_empty() {
        return;
    }
    let url = candidates.remove(0);
    if let Some(host) = browser.host() {
        host.download_image(
            Some(&CefString::from(url.as_str())),
            1,
            crate::favicons::REQUESTED_DIP,
            0,
            Some(&mut FaviconDownload::new(browser.clone(), page_id, generation, candidates)),
        );
    }
}

wrap_download_image_callback! {
    struct FaviconDownload { browser: Browser, page_id: i32, generation: u64, fallbacks: Vec<String> }
    impl DownloadImageCallback {
        fn on_download_image_finished(&self, _image_url: Option<&CefString>, _http_status_code: i32, image: Option<&mut Image>) {
            let png = image
                .filter(|image| image.is_empty() == 0)
                .and_then(|image| {
                    // CEF refuse des dimensions nulles; `favicons` relit l’en-tête PNG.
                    let (mut width, mut height) = (0, 0);
                    image.as_png(1.0, 1, Some(&mut width), Some(&mut height))
                })
                .map(|value| {
                    let mut bytes = vec![0; value.size()];
                    let read = value.data(Some(&mut bytes), 0);
                    bytes.truncate(read);
                    bytes
                });
            let accepted = png.map_or(Err("image absente"), |png| {
                STATE.with(|state| {
                    state.borrow_mut().as_mut().map_or(Ok(None), |state| {
                        state.favicons.accept(self.page_id, self.generation, &png)
                    })
                })
            });
            match accepted {
                Ok(Some(favicon)) => emit(Event::FaviconUpdated {
                    page_id: self.page_id,
                    favicon_key: Some(favicon.key),
                    png_base64: Some(favicon.png_base64),
                }),
                Ok(None) => {}
                // Le badge à lettre reste affiché si aucun candidat n’est utilisable.
                Err(_) => request_favicon(&self.browser, self.page_id, self.generation, self.fallbacks.clone()),
            }
        }
    }
}

wrap_display_handler! {
    pub struct Display;
    impl DisplayHandler {
        fn on_fullscreen_mode_change(&self, browser: Option<&mut Browser>, fullscreen: i32) {
            if let Some(host) = browser.and_then(|browser| browser.host()) {
                crate::native_metrics::fullscreen(host.window_handle().0 as _, false);
                if fullscreen != 0 {
                    // Page fullscreen stays inside Desktop's child hierarchy.
                    // Exit it rather than let Chrome replace the shell frame.
                    host.exit_fullscreen(1);
                }
            }
        }
        fn on_address_change(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _url: Option<&CefString>) {
            if frame.is_some_and(|f| f.is_main() != 0)
                && let Some(browser) = browser
            {
                emit_page_metadata(browser, None);
            }
        }
        fn on_favicon_urlchange(&self, browser: Option<&mut Browser>, icon_urls: Option<&mut CefStringList>) {
            let (Some(browser), Some(icon_urls)) = (browser, icon_urls) else { return; };
            // `clone()` rendrait une liste vide : la liaison ne sait lire que
            // l’original, qu’il faut donc prendre.
            let candidates = std::mem::take(icon_urls)
                .into_iter()
                .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
                .take(MAX_FAVICON_CANDIDATES)
                .collect::<Vec<_>>();
            let page_id = logical_page_id(browser.identifier());
            let generation = STATE.with(|state| {
                state.borrow().as_ref()?.favicons.generation(page_id)
            });
            if let Some(generation) = generation {
                request_favicon(browser, page_id, generation, candidates);
            }
        }
        fn on_title_change(&self, browser: Option<&mut Browser>, title: Option<&CefString>) {
            let Some(title) = title.map(ToString::to_string) else { return; };
            let Some(browser) = browser else { return; };
            if active().is_some_and(|current| {
                logical_page_id(current.identifier()) == logical_page_id(browser.identifier())
            })
                && let Some(frame) = browser.main_frame()
                && matches!(CefString::from(&frame.url()).to_string().as_str(), "chrome://bookmarks/" | "chrome://bookmarks")
                && let Some(receipt) = title.strip_prefix("__TRACK_CONTENT_BOOKMARK_RESULT__:")
            {
                let mut fields = receipt.splitn(3, ':');
                if let (Some(request_id), Some(status), Some(value)) = (fields.next(), fields.next(), fields.next())
                    && !request_id.is_empty()
                    && request_id.len() <= 80
                    && request_id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                {
                    match status {
                        "ok" if !value.is_empty() && value.len() <= 80 => emit(Event::BookmarkOperationResult {
                            request_id: request_id.to_owned(),
                            item_id: Some(value.to_owned()),
                            error: None,
                        }),
                        "err" if value.len() <= 64 => emit(Event::BookmarkOperationResult {
                            request_id: request_id.to_owned(),
                            item_id: None,
                            error: Some(value.to_owned()),
                        }),
                        _ => {}
                    }
                }
            }
            let main_url = browser
                .main_frame()
                .map(|frame| CefString::from(&frame.url()).to_string())
                .unwrap_or_default();
            let title_ready = is_meaningful_page_ready_title(&title, &main_url);
            emit_page_metadata(browser, Some(title));
            if title_ready {
                mark_page_ready(browser, false);
            }
        }
    }
}

pub(super) fn valid_bookmark_import(
    request_id: &str,
    title: &str,
    url: &str,
    folder_title: &str,
) -> bool {
    let authority = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .and_then(|rest| rest.split(['/', '?', '#']).next());
    valid_request_id(request_id)
        && !title.trim().is_empty()
        && title.len() <= 512
        && !title.chars().any(char::is_control)
        && folder_title == "site content"
        && url.len() <= 4096
        && !url.chars().any(char::is_control)
        && authority.is_some_and(|host| {
            !host.is_empty() && !host.contains('@') && !host.chars().any(char::is_whitespace)
        })
}

pub(super) fn bookmark_operation_script(
    request_id: &str,
    title: Option<&str>,
    url: Option<&str>,
    occurrence: usize,
) -> Result<String, String> {
    let request_id = serde_json::to_string(request_id).map_err(|error| error.to_string())?;
    let operation = if title.is_some() && url.is_some() {
        "\"add\""
    } else {
        "\"ensure\""
    };
    let title =
        serde_json::to_string(title.unwrap_or_default()).map_err(|error| error.to_string())?;
    let url = serde_json::to_string(url.unwrap_or_default()).map_err(|error| error.to_string())?;
    let folder_title = serde_json::to_string("site content").map_err(|error| error.to_string())?;
    let script = r#"((rid,operation,folderTitle,title,url,occurrence)=>{
const finish=(status,value)=>{document.title=`__TRACK_CONTENT_BOOKMARK_RESULT__:${rid}:${status}:${value}`;};
const callApi=(method,...args)=>new Promise((resolve,reject)=>{
chrome.bookmarks[method](...args,value=>{
const error=chrome.runtime?.lastError;
error?reject(error):resolve(value);
});
});
const ensureFolder=async()=>{
const roots=await callApi("getTree");
const topChildren=roots?.[0]?.children||[];
const other=topChildren.find(node=>node.id==="2"||node.title==="Other bookmarks"||node.title==="Autres favoris");
if(!other)throw Error("other_root_missing");
let folder=(other.children||[]).find(node=>node.type==="folder"&&node.title?.trim().toLocaleLowerCase()===folderTitle.toLocaleLowerCase());
const bookmarkBar=topChildren.find(node=>node.id==="1"||node.title==="Bookmarks bar"||node.title==="Barre de favoris");
const legacyFolders=[
...(other.children||[]).filter(node=>node.type==="folder"&&node.title==="Track Content"),
...(bookmarkBar?.children||[]).filter(node=>node.type==="folder"&&node.title==="Track Content")
];
const mergeLegacyFolder=async(legacy,target)=>{
const children=await callApi("getChildren",legacy.id);
for(const child of children||[]){
const targetChildren=await callApi("getChildren",target.id);
await callApi("move",child.id,{parentId:target.id,index:targetChildren.length});
}
await callApi("remove",legacy.id);
};
if(folder){
if(folder.title!==folderTitle)folder=await callApi("update",folder.id,{title:folderTitle});
for(const legacy of legacyFolders){
if(legacy.id!==folder.id)await mergeLegacyFolder(legacy,folder);
}
return folder;
}
if(legacyFolders.length){
const [legacy,...remaining]=legacyFolders;
const alreadyInOther=(other.children||[]).some(node=>node.id===legacy.id);
if(!alreadyInOther)await callApi("move",legacy.id,{parentId:other.id,index:(other.children||[]).length});
folder=await callApi("update",legacy.id,{title:folderTitle});
for(const extra of remaining)await mergeLegacyFolder(extra,folder);
return folder;
}
return await callApi("create",{parentId:other.id,title:folderTitle});
};
const run=async()=>{
try{
if(location.href!=="chrome://bookmarks/"&&location.href!=="chrome://bookmarks")throw Error("manager_not_open");
if(!globalThis.chrome?.bookmarks)throw Error("bookmark_api_unavailable");
const folder=await ensureFolder();
if(operation==="ensure"){finish("ok",folder.id);return;}
const children=await callApi("getChildren",folder.id);
const duplicates=(children||[]).filter(node=>node.title===title&&node.url===url);
if(duplicates[occurrence]){finish("ok",duplicates[occurrence].id);return;}
const created=await callApi("create",{parentId:folder.id,index:(children||[]).length,title,url});
finish("ok",created.id);
}catch(error){
const code=["manager_not_open","bookmark_api_unavailable","other_root_missing"].includes(error?.message)?error.message:"api_error";
finish("err",code);
}
};
globalThis.__trackContentBookmarkQueue=(globalThis.__trackContentBookmarkQueue||Promise.resolve()).then(run).catch(()=>finish("err","api_error"));
})(__REQUEST_ID__,__OPERATION__,__FOLDER_TITLE__,__TITLE__,__URL__,__OCCURRENCE__);"#;
    Ok(script
        .replace("__REQUEST_ID__", &request_id)
        .replace("__OPERATION__", operation)
        .replace("__FOLDER_TITLE__", &folder_title)
        .replace("__TITLE__", &title)
        .replace("__URL__", &url)
        .replace("__OCCURRENCE__", &occurrence.to_string()))
}
