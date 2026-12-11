#+build js
// Folders kept past a run, in a browser: a page's folders are its own, in
// its origin's private file system (`open_folder` there), and their grants
// are kept in the page's storage under `file`, a name rather than a path
// (a page has no disk), so the same calls keep and find them on a later
// visit.
package zgx

// Keeps `folder`'s grant under `file`; whether it was kept.
remember_folder :: proc(folder, file: string) -> bool {
	grant := Read_Into{allocator = context.temp_allocator}
	if !zgx_folder_grant(raw_str(folder), read_into, &grant, nil) {return false}
	return zgx_keep(raw_str(file), raw_str(grant.text), false)
}
// The folder whose grant `file` keeps, made with `allocator`, if it still
// resolves (not ok: none kept, or the page's storage cleared of it).
remembered_folder :: proc(file: string, allocator := context.allocator) -> (folder: string, ok: bool) {
	grant := Read_Into{allocator = context.temp_allocator}
	if !zgx_kept(raw_str(file), read_into, &grant, nil) {return "", false}
	into := Resolved_Into{allocator = allocator}
	if !zgx_folder_resolve(raw_data(grant.text), uint(len(grant.text)), resolved_into, &into, nil) {return "", false}
	return into.path, true
}
// Ends the access `remembered_folder` began to `folder`.
release_folder :: proc(folder: string) {zgx_folder_release(raw_str(folder))}
// Keeps the grant under `file` no more: a later `remembered_folder(file)`
// is not ok. This run's access stays.
forget_folder :: proc(file: string) -> bool {return zgx_keep(raw_str(file), {}, true)}
