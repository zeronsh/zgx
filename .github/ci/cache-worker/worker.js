// CI's remote compile cache: sccache's WebDAV backend over an R2 bucket.
// See README.md beside this file for what it serves, who may write, and how
// it is deployed.
//
// sccache (through opendal's webdav service) reads with GET, asks whether
// a path is there with PROPFIND (Depth 0), makes parent directories with
// MKCOL before a PUT, and writes with PUT. R2 has no directories: MKCOL is
// a no-op and every path ending in `/` is a collection that exists.
//
// A request carries `Authorization: Bearer <token>`. Only the SHA-256 of
// each token is kept, as the secrets RO_TOKEN_SHA256 (reads) and
// RW_TOKEN_SHA256 (reads and writes). Anything else is refused.

const KEY = /^[A-Za-z0-9._\-\/]{1,512}$/;

export default {
  async fetch(request, env) {
    const access = await authorize(request, env);
    if (!access) return new Response("unauthorized\n", { status: 401 });

    const url = new URL(request.url);
    let path;
    try {
      path = decodeURIComponent(url.pathname).replace(/^\/+/, "");
    } catch {
      return new Response("bad path\n", { status: 400 });
    }
    if (path !== "" && (!KEY.test(path) || path.split("/").some((part) => part === "." || part === ".."))) {
      return new Response("bad path\n", { status: 400 });
    }
    const directory = path === "" || path.endsWith("/");
    const key = env.PREFIX + path;
    const write = request.method === "PUT" || request.method === "MKCOL";
    if (write && access !== "rw") return new Response("read-only token\n", { status: 403 });

    switch (request.method) {
      case "GET":
      case "HEAD": {
        if (directory) return new Response(null, { status: 404 });
        const object = request.method === "GET" ? await env.BUCKET.get(key) : await env.BUCKET.head(key);
        if (!object) return new Response(null, { status: 404 });
        const headers = new Headers({
          "content-length": String(object.size),
          "etag": object.httpEtag,
          "last-modified": object.uploaded.toUTCString(),
          "content-type": "application/octet-stream",
        });
        return new Response(request.method === "GET" ? object.body : null, { headers });
      }
      case "PROPFIND": {
        if (directory) return multistatus(url.pathname, null);
        const object = await env.BUCKET.head(key);
        if (!object) return new Response(null, { status: 404 });
        return multistatus(url.pathname, object);
      }
      case "MKCOL":
        return new Response(null, { status: 201 });
      case "PUT": {
        if (directory) return new Response("not a file\n", { status: 409 });
        const length = Number(request.headers.get("content-length"));
        if (!Number.isFinite(length) || length < 0 || !request.headers.has("content-length")) {
          return new Response("content-length required\n", { status: 411 });
        }
        if (length > Number(env.MAX_BYTES)) return new Response("too large\n", { status: 413 });
        await env.BUCKET.put(key, request.body, { httpMetadata: { contentType: "application/octet-stream" } });
        return new Response(null, { status: 201 });
      }
      default:
        return new Response("method not allowed\n", { status: 405, headers: { allow: "GET, HEAD, PROPFIND, MKCOL, PUT" } });
    }
  },
};

async function authorize(request, env) {
  const header = request.headers.get("authorization") || "";
  const match = /^Bearer (\S{16,512})$/.exec(header);
  if (!match) return null;
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(match[1])));
  if (env.RW_TOKEN_SHA256 && same(digest, env.RW_TOKEN_SHA256)) return "rw";
  if (env.RO_TOKEN_SHA256 && same(digest, env.RO_TOKEN_SHA256)) return "ro";
  return null;
}

function same(digest, hex) {
  const want = new Uint8Array(32);
  if (!/^[0-9a-f]{64}$/.test(hex)) return false;
  for (let i = 0; i < 32; i++) want[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  return crypto.subtle.timingSafeEqual(digest, want);
}

function multistatus(href, object) {
  const props = object
    ? `<D:resourcetype/><D:getcontentlength>${object.size}</D:getcontentlength>` +
      `<D:getlastmodified>${object.uploaded.toUTCString()}</D:getlastmodified>` +
      `<D:getetag>${escape(object.httpEtag)}</D:getetag>` +
      `<D:getcontenttype>application/octet-stream</D:getcontenttype>`
    : // opendal reads a date from every entry, directories' too.
      `<D:resourcetype><D:collection/></D:resourcetype>` +
      `<D:getlastmodified>${new Date(0).toUTCString()}</D:getlastmodified>`;
  const body =
    `<?xml version="1.0" encoding="utf-8"?>\n` +
    `<D:multistatus xmlns:D="DAV:"><D:response><D:href>${escape(href)}</D:href>` +
    `<D:propstat><D:prop>${props}</D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat>` +
    `</D:response></D:multistatus>\n`;
  return new Response(body, { status: 207, headers: { "content-type": "application/xml; charset=utf-8" } });
}

function escape(text) {
  return text.replace(/[<>&"']/g, (c) => ({ "<": "&lt;", ">": "&gt;", "&": "&amp;", '"': "&quot;", "'": "&apos;" })[c]);
}
