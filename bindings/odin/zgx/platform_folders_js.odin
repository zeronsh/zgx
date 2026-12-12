#+build js
// Folders kept past a run, in a browser: a page is given no folders, so
// none is kept (one of docs/odin.md's browser gaps). Each says so as the
// desktop's does when it can't.
package zgx

// Not kept: false.
remember_folder :: proc(folder, file: string) -> bool {return false}
// None: not ok.
remembered_folder :: proc(file: string, allocator := context.allocator) -> (folder: string, ok: bool) {return "", false}
// Nothing to end.
release_folder :: proc(folder: string) {}
// None kept: false.
forget_folder :: proc(file: string) -> bool {return false}
