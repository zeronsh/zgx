//! The browser as zgx's `Platform` (`zgx::platform`): the clipboard, text
//! and HTML both ways, and links opened in a tab of their own. Provided
//! around every mounted view (`mount`), as a desktop window provides its
//! own, so `cx.service::<PlatformService>()` and Luau's `ui.clipboard`
//! reach it.
//!
//! A page reads the clipboard only inside a paste event, so reads give the
//! paste being handled, else what the page last copied, cut, pasted or
//! wrote. A key a keymap binds to paste (⌘V, Ctrl+V) runs its action when
//! the paste event comes, so it reads what is pasted (`js/zgx-dom.js`).
//! Writes go through `navigator.clipboard.write`, `text/plain` with
//! `text/html` beside it; a write with types of the app's own copies as a
//! person's ⌘C does, setting them on the copy event's data, which a page
//! reads back in its paste (Chromium keeps them as its web custom data). A
//! paste's types beyond text and HTML read back as it brings them.
//!
//! Files come as a page has them: picked in the browser's file picker,
//! saved through its save picker (or downloaded), kept by the page under
//! paths of zgx's naming, which `read_file` and `write_file` reach.

use crate::js;
use std::path::{Path, PathBuf};
use wasm_bindgen::prelude::*;
use zgx::platform::{FilePicker, Pending, Platform};

pub(crate) struct Browser;

impl Platform for Browser {
    fn clipboard_text(&self) -> Option<String> {
        js::zgx_clipboard_text()
    }
    fn set_clipboard_text(&self, text: String) -> bool {
        js::zgx_clipboard_write(&text, None)
    }
    fn clipboard_html(&self) -> Option<String> {
        js::zgx_clipboard_html()
    }
    fn set_clipboard_rich_text(&self, text: String, html: String) -> bool {
        js::zgx_clipboard_write(&text, Some(html))
    }
    fn set_clipboard_typed(
        &self,
        text: String,
        html: Option<String>,
        types: &[(String, String)],
    ) -> bool {
        if types.is_empty() {
            return js::zgx_clipboard_write(&text, html);
        }
        let types = (types.iter())
            .flat_map(|(kind, value)| [kind.clone(), value.clone()])
            .collect();
        js::zgx_clipboard_write_typed(&text, html, types)
    }
    /// One `ClipboardItem`: the PNG as `image/png` beside the text and
    /// HTML. A page's own types can't go with an image (a copy event's
    /// data takes none), so here they are left out; whether the write was
    /// asked, as `set_clipboard_text`'s is.
    fn set_clipboard_typed_image(
        &self,
        text: String,
        html: Option<String>,
        types: &[(String, String)],
        png: std::sync::Arc<[u8]>,
    ) -> Pending<bool> {
        let _ = types;
        let asked = js::zgx_clipboard_write_image(&text, html, &png);
        Box::pin(async move { asked })
    }
    fn clipboard_types(&self) -> Vec<String> {
        js::zgx_clipboard_types().into_iter().step_by(2).collect()
    }
    fn clipboard_typed(&self, mime: &str) -> Option<String> {
        js::zgx_clipboard_typed(mime)
    }
    fn open_url(&self, url: &str) -> bool {
        js::zgx_open_url(url)
    }
    /// Canvas 2D on a canvas no one sees, read back now (`canvas::picture`).
    fn picture(
        &self,
        canvas: &zgx::canvas::Canvas,
        picture: zgx::platform::Picture,
    ) -> Option<Result<zgx::image::ImageData, String>> {
        Some(crate::canvas::picture(canvas, picture))
    }
    /// The browser's file picker (an `<input type=file>`): the files picked
    /// are kept by the page as `/picked/<n>/<name>`, read as asked
    /// (`read_file`). Its title and folder are the browser's own.
    fn open_files(&self, picker: FilePicker) -> Pending<Result<Vec<PathBuf>, String>> {
        let accept = (picker.filters.iter())
            .flat_map(|(_, extensions)| extensions.iter().map(|e| format!(".{e}")))
            .collect::<Vec<_>>()
            .join(",");
        let (tell, mut heard) = zgx::task::latest::<Vec<PathBuf>>();
        let done = Closure::once_into_js(move |paths: JsValue| {
            let paths = js_sys::Array::from(&paths);
            let paths = paths.iter().filter_map(|p| p.as_string());
            tell.send(paths.map(PathBuf::from).collect());
        });
        js::zgx_files_open(&accept, picker.multiple, done);
        Box::pin(async move { Ok(heard.recv().await.unwrap_or_default()) })
    }
    /// The browser's save picker (`showSaveFilePicker`) where it has one,
    /// the file written through the handle it gives; elsewhere no dialog
    /// shows, and each write downloads the file whole, named as `picker`
    /// suggests. Kept as `/saved/<n>/<name>`.
    fn save_file(&self, picker: FilePicker) -> Pending<Result<Option<PathBuf>, String>> {
        let filters = (picker.filters.into_iter())
            .flat_map(|(name, extensions)| [name, extensions.join(",")])
            .collect();
        let (tell, mut heard) = zgx::task::latest::<Result<Option<PathBuf>, String>>();
        let done = Closure::once_into_js(move |path: JsValue, error: JsValue| {
            tell.send(match error.as_string() {
                Some(why) => Err(why),
                None => Ok(path.as_string().map(PathBuf::from)),
            });
        });
        let name = picker.file_name.unwrap_or_default();
        js::zgx_files_save(&name, filters, done);
        Box::pin(async move { heard.recv().await.unwrap_or(Ok(None)) })
    }
    fn read_file(&self, path: &Path) -> Option<Pending<Result<Vec<u8>, String>>> {
        let path = kept(path)?;
        let (tell, mut heard) = zgx::task::latest::<Result<Vec<u8>, String>>();
        let done = Closure::once_into_js(move |bytes: JsValue, error: JsValue| {
            tell.send(match error.as_string() {
                Some(why) => Err(why),
                None => Ok(js_sys::Uint8Array::new(&bytes).to_vec()),
            });
        });
        js::zgx_files_read(&path, done);
        Some(Box::pin(async move {
            (heard.recv().await).unwrap_or_else(|| Err("the read was dropped".into()))
        }))
    }
    fn write_file(
        &self,
        path: &Path,
        bytes: Vec<u8>,
        append: bool,
    ) -> Option<Pending<Result<(), String>>> {
        let path = kept(path)?;
        let (tell, mut heard) = zgx::task::latest::<Result<(), String>>();
        let done = Closure::once_into_js(move |error: JsValue| {
            tell.send(error.as_string().map_or(Ok(()), Err));
        });
        js::zgx_files_write(&path, bytes, append, done);
        Some(Box::pin(async move {
            (heard.recv().await).unwrap_or_else(|| Err("the write was dropped".into()))
        }))
    }
    /// No folder of the person's: the page's own, in its origin's private
    /// file system (OPFS), named by `picker`'s `file_name` (else "folder"),
    /// kept by the browser across visits. No dialog shows.
    fn open_folder(&self, picker: FilePicker) -> Pending<Result<Option<PathBuf>, String>> {
        let name = picker.file_name.unwrap_or_else(|| "folder".into());
        let result =
            match name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
                true => Err(format!("`{name}`: not a folder's name")),
                false => Ok(Some(PathBuf::from(js::zgx_files_folder(&name)))),
            };
        Box::pin(async move { result })
    }
    fn list_folder(
        &self,
        path: &Path,
        recursive: bool,
        limit: usize,
    ) -> Option<Pending<Result<Vec<zgx::platform::FolderEntry>, String>>> {
        let path = kept(path)?;
        let (tell, mut heard) = zgx::task::latest::<Result<Vec<_>, String>>();
        let done = Closure::once_into_js(move |entries: JsValue, error: JsValue| {
            tell.send(match error.as_string() {
                Some(why) => Err(why),
                None => {
                    let flat = js_sys::Array::from(&entries).to_vec();
                    Ok(flat
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|entry| zgx::platform::FolderEntry {
                            path: entry[0].as_string().unwrap_or_default(),
                            folder: entry[1].as_bool().unwrap_or(false),
                            size: entry[2].as_f64().unwrap_or(0.) as u64,
                        })
                        .collect())
                }
            });
        });
        js::zgx_files_list(&path, recursive, limit as f64, done);
        Some(Box::pin(async move {
            (heard.recv().await).unwrap_or_else(|| Err("the list was dropped".into()))
        }))
    }
    /// A folder of the page's own (`open_folder`) is there while the
    /// browser keeps the page's storage.
    fn resolve_folder(&self, grant: &[u8]) -> Option<zgx::platform::ResolvedFolder> {
        let path = std::str::from_utf8(grant).ok()?;
        kept(Path::new(path))?;
        Some(zgx::platform::ResolvedFolder::new(PathBuf::from(path)))
    }
    /// In the page's `localStorage` (text only).
    fn keep(&self, key: &str, value: Option<&[u8]>) -> bool {
        match value {
            Some(value) => match std::str::from_utf8(value) {
                Ok(value) => js::zgx_keep(key, Some(value.to_owned())),
                Err(_) => false,
            },
            None => js::zgx_keep(key, None),
        }
    }
    fn kept(&self, key: &str) -> Option<Vec<u8>> {
        js::zgx_kept(key).map(String::into_bytes)
    }
    fn file_size(&self, path: &Path) -> Option<u64> {
        let size = js::zgx_files_size(path.to_str()?);
        (size >= 0.).then_some(size as u64)
    }
}

/// `path` as the page keeps it, if it does (a file picked or chosen to
/// save).
fn kept(path: &Path) -> Option<String> {
    let path = path.to_str()?;
    (js::zgx_files_size(path) >= 0.).then(|| path.to_owned())
}
