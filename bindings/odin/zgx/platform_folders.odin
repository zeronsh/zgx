#+build !js
// Folders kept past a run, in a file of the app's own data (platform.odin
// says how); in a browser, platform_folders_js.odin's.
package zgx

import "base:runtime"
import "core:os"
import "core:strings"

// Keeps `folder`'s grant in `file`; whether the platform made one and it
// was written.
remember_folder :: proc(folder, file: string) -> bool {
	grant := Read_Into{allocator = context.temp_allocator}
	if !zgx_folder_grant(raw_str(folder), read_into, &grant, nil) {return false}
	return os.write_entire_file(file, transmute([]u8)grant.text) == nil
}

@(private)
Resolved_Into :: struct {
	path:      string,
	renewed:   []u8,
	stale:     bool,
	allocator: runtime.Allocator,
}
@(private)
resolved_into :: proc "c" (data, _: rawptr, path, renewed: Raw_Str, has_renewed: bool) {
	context = handler_context
	into := cast(^Resolved_Into)data
	into.path = strings.clone(string(path.at[:path.len]), into.allocator)
	if has_renewed {
		into.renewed = transmute([]u8)strings.clone(string(renewed.at[:renewed.len]), context.temp_allocator)
		into.stale = true
	}
}

// The folder whose grant `file` keeps, made with `allocator`, if it still
// resolves (not ok: no file, the folder gone, or the grant refused); its
// access begun until `release_folder`. A stale grant (the folder moved) is
// renewed in `file`.
remembered_folder :: proc(file: string, allocator := context.allocator) -> (folder: string, ok: bool) {
	grant, err := os.read_entire_file(file, context.temp_allocator)
	if err != nil {return "", false}
	into := Resolved_Into{allocator = allocator}
	if !zgx_folder_resolve(raw_data(grant), uint(len(grant)), resolved_into, &into, nil) {return "", false}
	if into.stale {_ = os.write_entire_file(file, into.renewed)}
	return into.path, true
}
// Ends the access `remembered_folder` began to `folder`.
release_folder :: proc(folder: string) {zgx_folder_release(raw_str(folder))}
// Keeps the grant in `file` no more (Luau's `folder:forget()`): a later
// `remembered_folder(file)` is not ok. This run's access stays.
forget_folder :: proc(file: string) -> bool {return os.remove(file) == nil}
