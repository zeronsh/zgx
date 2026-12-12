// The page's app files followed as `zgx serve` says they change (zgx-dom's
// `served.rs`). Only a page it serves has `globalThis.zgxServe` (set first
// in each HTML page it serves), so only such a page subscribes. Each change
// names its files by their paths in the app's folder: the changed ones are
// read from the server into `globalThis.zgxAppFiles.files` (made if the
// page had none), the removed ones taken out, and then `told` hears the
// paths, one change at a time, in order.
let source = null;

export function zgx_served_follow(told) {
	const served = globalThis.zgxServe;
	if (!served || typeof served.changes !== "string" || typeof EventSource !== "function") return false;
	if (source) return true;
	source = new EventSource(served.changes);
	let applied = Promise.resolve();
	source.onmessage = (event) => {
		applied = applied.then(() => apply(JSON.parse(event.data), served.files, told)).catch((error) => {
			console.error("zgx serve: a change couldn't be applied:", error);
		});
	};
	return true;
}

async function apply(said, files, told) {
	const app = (globalThis.zgxAppFiles ??= { root: said.root, files: {} });
	const read = await Promise.all(
		said.changed.map(async (path) => {
			const url = files + path.split("/").map(encodeURIComponent).join("/");
			const answer = await fetch(url, { cache: "no-store" });
			return answer.ok ? [path, new Uint8Array(await answer.arrayBuffer())] : [path, null];
		}),
	);
	for (const [path, bytes] of read) {
		if (bytes) app.files[path] = bytes;
		else delete app.files[path];
	}
	for (const path of said.removed) delete app.files[path];
	told([...said.changed, ...said.removed]);
}
