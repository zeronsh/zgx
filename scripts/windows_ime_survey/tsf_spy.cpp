// What an app's text store and the Text Services Framework say to each other,
// for scripts/windows_ime_survey.py: loaded into the app (its UI thread calls
// `spy_install` before it makes its first TSF context), it patches the
// framework's document manager so that every text store a context is made
// with is watched. Each call the framework makes of the store (ITextStoreACP
// or ITextStoreACP2: the lock asked, the selection, the text and its boxes
// read, what is inserted), each the store makes of the framework's sink (the
// lock granted, text, selection and layout changed), the composition's
// start, update and end the store is told as its owner, and the focus the
// app gives the framework, goes to the file named by TSF_SPY_LOG as a JSON
// line, with QueryPerformanceCounter's seconds (Python's time.perf_counter)
// and how deep in other calls it came.
//
//   cl /nologo /LD /EHsc /O2 /std:c++17 tsf_spy.cpp ole32.lib oleaut32.lib /Fe:tsf_spy.dll
//
// Patching a vtable patches every object of its class in the process: the
// same store class's other instances are watched too, which is what is
// wanted. Nothing is unpatched; the app exits with it.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <ole2.h>
#include <msctf.h>
#include <textstor.h>
#include <cstdio>
#include <map>
#include <mutex>
#include <string>

namespace {

// ITextStoreACP2's id, which older headers (MinGW's) lack.
const IID kTextStoreACP2 = {0xf86ad89f, 0x5fe4, 0x4b8d, {0xbb, 0x9f, 0xef, 0x37, 0x97, 0xa8, 0x4f, 0x1f}};

std::mutex g_lock;
HANDLE g_file = INVALID_HANDLE_VALUE;
double g_frequency = 0;
thread_local int t_depth = 0;

std::string utf8(const wchar_t* text, int length) {
    if (!text || length <= 0) return {};
    int size = WideCharToMultiByte(CP_UTF8, 0, text, length, nullptr, 0, nullptr, nullptr);
    std::string out(size, '\0');
    WideCharToMultiByte(CP_UTF8, 0, text, length, out.data(), size, nullptr, nullptr);
    return out;
}

std::string quote(const std::string& text) {
    std::string out = "\"";
    for (unsigned char c : text) {
        switch (c) {
        case '"': out += "\\\""; break;
        case '\\': out += "\\\\"; break;
        case '\n': out += "\\n"; break;
        case '\r': out += "\\r"; break;
        case '\t': out += "\\t"; break;
        default:
            if (c < 0x20) {
                char buffer[8];
                sprintf_s(buffer, "\\u%04x", c);
                out += buffer;
            } else {
                out += static_cast<char>(c);
            }
        }
    }
    return out + "\"";
}

std::string guid(const GUID& id) {
    wchar_t buffer[64];
    int length = StringFromGUID2(id, buffer, 64);
    return quote(utf8(buffer, length > 0 ? length - 1 : 0));
}

std::string num(long long value) { return std::to_string(value); }

std::string rect(const RECT& r) {
    return "[" + num(r.left) + "," + num(r.top) + "," + num(r.right - r.left) + "," + num(r.bottom - r.top) + "]";
}

// One line: {"t":…,"depth":…,"call":"…",<fields>}.
void emit(const char* call, const std::string& fields) {
    LARGE_INTEGER now;
    QueryPerformanceCounter(&now);
    char time[32];
    sprintf_s(time, "%.6f", now.QuadPart / g_frequency);
    std::string line = std::string("{\"t\":") + time + ",\"depth\":" + num(t_depth) + ",\"thread\":" +
                       num(GetCurrentThreadId()) + ",\"call\":" + quote(call) +
                       (fields.empty() ? "" : "," + fields) + "}\n";
    std::lock_guard<std::mutex> guard(g_lock);
    if (g_file != INVALID_HANDLE_VALUE) {
        DWORD written;
        WriteFile(g_file, line.data(), static_cast<DWORD>(line.size()), &written, nullptr);
    }
}

std::string hr(HRESULT value) {
    char buffer[16];
    sprintf_s(buffer, "\"0x%08lx\"", static_cast<unsigned long>(value));
    return std::string("\"hr\":") + buffer;
}

// Nested calls (the framework reading the store inside its lock grant) log
// one deeper.
struct Depth {
    Depth() { ++t_depth; }
    ~Depth() { --t_depth; }
};

// The original methods, by vtable and a method's own number (not its slot:
// ITextStoreACP and ITextStoreACP2 share the hooks at different slots).
std::map<void**, std::map<int, void*>> g_original;

void* original(void* self, int method) {
    std::lock_guard<std::mutex> guard(g_lock);
    return g_original[*static_cast<void***>(self)][method];
}

bool patch(void* self, int slot, int method, void* hook) {
    void** table = *static_cast<void***>(self);
    std::lock_guard<std::mutex> guard(g_lock);
    auto& methods = g_original[table];
    if (methods.count(method)) return false;
    DWORD old;
    if (!VirtualProtect(&table[slot], sizeof(void*), PAGE_EXECUTE_READWRITE, &old)) return false;
    methods[method] = table[slot];
    table[slot] = hook;
    VirtualProtect(&table[slot], sizeof(void*), old, &old);
    FlushInstructionCache(GetCurrentProcess(), &table[slot], sizeof(void*));
    return true;
}

template <typename F> F orig(void* self, int method) { return reinterpret_cast<F>(original(self, method)); }

// Method numbers.
enum Method {
    // ITextStoreACP(2): slot 3 + the number, in both (ACP2 has no GetWnd).
    AdviseSink, UnadviseSink, RequestLock, GetStatus, QueryInsert, GetSelection, SetSelection, GetText,
    SetText, GetFormattedText, GetEmbedded, QueryInsertEmbedded, InsertEmbedded, InsertTextAtSelection,
    InsertEmbeddedAtSelection, RequestSupportedAttrs, RequestAttrsAtPosition, RequestAttrsTransitioningAtPosition,
    FindNextAttrTransition, RetrieveRequestedAttrs, GetEndACP, GetActiveView, GetACPFromPoint, GetTextExt,
    GetScreenExt, GetWnd,
    // ITextStoreACPSink.
    SinkOnTextChange = 100, SinkOnSelectionChange, SinkOnLayoutChange, SinkOnStatusChange, SinkOnAttrsChange,
    SinkOnLockGranted, SinkOnStartEditTransaction, SinkOnEndEditTransaction,
    // ITfContextOwnerCompositionSink.
    OwnerOnStart = 200, OwnerOnUpdate, OwnerOnEnd,
    // ITfDocumentMgr, ITfThreadMgr, ITfContextOwnerCompositionServices.
    DocCreateContext = 300, ThreadSetFocus, ThreadAssociateFocus, ServicesTerminate,
};

std::string range_of(ITfRange* range) {
    if (!range) return "null";
    ITfRangeACP* acp = nullptr;
    if (FAILED(range->QueryInterface(IID_ITfRangeACP, reinterpret_cast<void**>(&acp))) || !acp) return "null";
    LONG start = 0, length = 0;
    HRESULT result = acp->GetExtent(&start, &length);
    acp->Release();
    return SUCCEEDED(result) ? "[" + num(start) + "," + num(start + length) + "]" : "null";
}

std::string composition(ITfCompositionView* view) {
    if (!view) return "null";
    ITfRange* range = nullptr;
    std::string out = "null";
    if (SUCCEEDED(view->GetRange(&range)) && range) {
        out = range_of(range);
        range->Release();
    }
    return out;
}

// ---- The framework's sink, as the store tells it.

HRESULT STDMETHODCALLTYPE OnTextChange(ITextStoreACPSink* self, DWORD flags, const TS_TEXTCHANGE* change) {
    emit("Sink.OnTextChange", "\"flags\":" + num(flags) + (change ? ",\"start\":" + num(change->acpStart) +
        ",\"old_end\":" + num(change->acpOldEnd) + ",\"new_end\":" + num(change->acpNewEnd) : ""));
    Depth depth;
    return orig<decltype(&OnTextChange)>(self, SinkOnTextChange)(self, flags, change);
}
HRESULT STDMETHODCALLTYPE OnSelectionChange(ITextStoreACPSink* self) {
    emit("Sink.OnSelectionChange", "");
    Depth depth;
    return orig<decltype(&OnSelectionChange)>(self, SinkOnSelectionChange)(self);
}
HRESULT STDMETHODCALLTYPE OnLayoutChange(ITextStoreACPSink* self, TsLayoutCode code, TsViewCookie view) {
    emit("Sink.OnLayoutChange", "\"code\":" + num(code) + ",\"view\":" + num(view));
    Depth depth;
    return orig<decltype(&OnLayoutChange)>(self, SinkOnLayoutChange)(self, code, view);
}
HRESULT STDMETHODCALLTYPE OnStatusChange(ITextStoreACPSink* self, DWORD flags) {
    emit("Sink.OnStatusChange", "\"flags\":" + num(flags));
    Depth depth;
    return orig<decltype(&OnStatusChange)>(self, SinkOnStatusChange)(self, flags);
}
HRESULT STDMETHODCALLTYPE OnAttrsChange(ITextStoreACPSink* self, LONG start, LONG end, ULONG count, const TS_ATTRID* ids) {
    emit("Sink.OnAttrsChange", "\"start\":" + num(start) + ",\"end\":" + num(end) + ",\"count\":" + num(count));
    Depth depth;
    return orig<decltype(&OnAttrsChange)>(self, SinkOnAttrsChange)(self, start, end, count, ids);
}
HRESULT STDMETHODCALLTYPE OnLockGranted(ITextStoreACPSink* self, DWORD flags) {
    emit("Sink.OnLockGranted", "\"flags\":" + num(flags));
    HRESULT result;
    {
        Depth depth;
        result = orig<decltype(&OnLockGranted)>(self, SinkOnLockGranted)(self, flags);
    }
    emit("Sink.OnLockGranted.end", hr(result));
    return result;
}
HRESULT STDMETHODCALLTYPE OnStartEditTransaction(ITextStoreACPSink* self) {
    emit("Sink.OnStartEditTransaction", "");
    return orig<decltype(&OnStartEditTransaction)>(self, SinkOnStartEditTransaction)(self);
}
HRESULT STDMETHODCALLTYPE OnEndEditTransaction(ITextStoreACPSink* self) {
    emit("Sink.OnEndEditTransaction", "");
    return orig<decltype(&OnEndEditTransaction)>(self, SinkOnEndEditTransaction)(self);
}

void watch_sink(IUnknown* sink) {
    ITextStoreACPSink* acp = nullptr;
    if (!sink || FAILED(sink->QueryInterface(IID_ITextStoreACPSink, reinterpret_cast<void**>(&acp))) || !acp) return;
    patch(acp, 3, SinkOnTextChange, reinterpret_cast<void*>(&OnTextChange));
    patch(acp, 4, SinkOnSelectionChange, reinterpret_cast<void*>(&OnSelectionChange));
    patch(acp, 5, SinkOnLayoutChange, reinterpret_cast<void*>(&OnLayoutChange));
    patch(acp, 6, SinkOnStatusChange, reinterpret_cast<void*>(&OnStatusChange));
    patch(acp, 7, SinkOnAttrsChange, reinterpret_cast<void*>(&OnAttrsChange));
    patch(acp, 8, SinkOnLockGranted, reinterpret_cast<void*>(&OnLockGranted));
    patch(acp, 9, SinkOnStartEditTransaction, reinterpret_cast<void*>(&OnStartEditTransaction));
    patch(acp, 10, SinkOnEndEditTransaction, reinterpret_cast<void*>(&OnEndEditTransaction));
    acp->Release();
}

// ---- The store, as the framework asks it. One set of hooks for both
// interfaces: their shared methods have the same signatures.

using Store = IUnknown;

HRESULT STDMETHODCALLTYPE S_AdviseSink(Store* self, REFIID riid, IUnknown* sink, DWORD mask) {
    emit("AdviseSink", "\"iid\":" + guid(riid) + ",\"mask\":" + num(mask));
    watch_sink(sink);
    return orig<decltype(&S_AdviseSink)>(self, AdviseSink)(self, riid, sink, mask);
}
HRESULT STDMETHODCALLTYPE S_RequestLock(Store* self, DWORD flags, HRESULT* session) {
    emit("RequestLock", "\"flags\":" + num(flags));
    HRESULT result;
    {
        Depth depth;
        result = orig<decltype(&S_RequestLock)>(self, RequestLock)(self, flags, session);
    }
    emit("RequestLock.end", hr(result) + ",\"session\":" + (session ? hr(*session).substr(5) : std::string("null")));
    return result;
}
HRESULT STDMETHODCALLTYPE S_GetStatus(Store* self, TS_STATUS* status) {
    HRESULT result = orig<decltype(&S_GetStatus)>(self, GetStatus)(self, status);
    emit("GetStatus", hr(result) + (SUCCEEDED(result) && status ? ",\"dynamic\":" + num(status->dwDynamicFlags) +
        ",\"static\":" + num(status->dwStaticFlags) : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_QueryInsert(Store* self, LONG start, LONG end, ULONG count, LONG* res_start, LONG* res_end) {
    HRESULT result = orig<decltype(&S_QueryInsert)>(self, QueryInsert)(self, start, end, count, res_start, res_end);
    emit("QueryInsert", "\"start\":" + num(start) + ",\"end\":" + num(end) + ",\"count\":" + num(count) + "," + hr(result) +
        (SUCCEEDED(result) && res_start && res_end ? ",\"answer\":[" + num(*res_start) + "," + num(*res_end) + "]" : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_GetSelection(Store* self, ULONG index, ULONG count, TS_SELECTION_ACP* selections, ULONG* fetched) {
    HRESULT result = orig<decltype(&S_GetSelection)>(self, GetSelection)(self, index, count, selections, fetched);
    std::string got;
    if (SUCCEEDED(result) && fetched && selections) {
        for (ULONG i = 0; i < *fetched; ++i) {
            const auto& s = selections[i];
            got += (i ? "," : "") + std::string("[") + num(s.acpStart) + "," + num(s.acpEnd) + "," +
                   (s.style.ase == TS_AE_START ? "\"start\"" : s.style.ase == TS_AE_END ? "\"end\"" : "\"none\"") + "," +
                   (s.style.fInterimChar ? "true" : "false") + "]";
        }
    }
    emit("GetSelection", "\"index\":" + num(static_cast<LONG>(index)) + ",\"count\":" + num(count) + "," + hr(result) +
        ",\"answer\":[" + got + "]");
    return result;
}
HRESULT STDMETHODCALLTYPE S_SetSelection(Store* self, ULONG count, const TS_SELECTION_ACP* selections) {
    std::string asked;
    for (ULONG i = 0; selections && i < count; ++i)
        asked += (i ? "," : "") + std::string("[") + num(selections[i].acpStart) + "," + num(selections[i].acpEnd) + "]";
    HRESULT result;
    {
        Depth depth;
        result = orig<decltype(&S_SetSelection)>(self, SetSelection)(self, count, selections);
    }
    emit("SetSelection", "\"asked\":[" + asked + "]," + hr(result));
    return result;
}
HRESULT STDMETHODCALLTYPE S_GetText(Store* self, LONG start, LONG end, WCHAR* plain, ULONG plain_size, ULONG* plain_got,
                                    TS_RUNINFO* runs, ULONG runs_size, ULONG* runs_got, LONG* next) {
    HRESULT result = orig<decltype(&S_GetText)>(self, GetText)(self, start, end, plain, plain_size, plain_got, runs,
                                                                runs_size, runs_got, next);
    std::string fields = "\"start\":" + num(start) + ",\"end\":" + num(end) + ",\"size\":" + num(plain_size) + "," + hr(result);
    if (SUCCEEDED(result)) {
        if (plain && plain_got) fields += ",\"text\":" + quote(utf8(plain, static_cast<int>(*plain_got)));
        if (runs && runs_got) {
            fields += ",\"runs\":[";
            for (ULONG i = 0; i < *runs_got; ++i)
                fields += (i ? "," : "") + std::string("[") + num(runs[i].uCount) + "," + num(runs[i].type) + "]";
            fields += "]";
        }
        if (next) fields += ",\"next\":" + num(*next);
    }
    emit("GetText", fields);
    return result;
}
HRESULT STDMETHODCALLTYPE S_SetText(Store* self, DWORD flags, LONG start, LONG end, const WCHAR* text, ULONG count, TS_TEXTCHANGE* change) {
    std::string fields = "\"flags\":" + num(flags) + ",\"start\":" + num(start) + ",\"end\":" + num(end) +
                         ",\"text\":" + quote(utf8(text, static_cast<int>(count)));
    HRESULT result;
    {
        Depth depth;
        result = orig<decltype(&S_SetText)>(self, SetText)(self, flags, start, end, text, count, change);
    }
    emit("SetText", fields + "," + hr(result) + (SUCCEEDED(result) && change ? ",\"change\":[" + num(change->acpStart) +
        "," + num(change->acpOldEnd) + "," + num(change->acpNewEnd) + "]" : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_QueryInsertEmbedded(Store* self, const GUID* service, const FORMATETC* format, BOOL* insertable) {
    HRESULT result = orig<decltype(&S_QueryInsertEmbedded)>(self, QueryInsertEmbedded)(self, service, format, insertable);
    emit("QueryInsertEmbedded", hr(result) + (SUCCEEDED(result) && insertable ? ",\"answer\":" + num(*insertable) : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_InsertTextAtSelection(Store* self, DWORD flags, const WCHAR* text, ULONG count, LONG* start, LONG* end, TS_TEXTCHANGE* change) {
    std::string fields = "\"flags\":" + num(flags) + ",\"text\":" + quote(utf8(text, static_cast<int>(count)));
    HRESULT result;
    {
        Depth depth;
        result = orig<decltype(&S_InsertTextAtSelection)>(self, InsertTextAtSelection)(self, flags, text, count, start, end, change);
    }
    emit("InsertTextAtSelection", fields + "," + hr(result) + (SUCCEEDED(result) && start && end ? ",\"answer\":[" +
        num(*start) + "," + num(*end) + "]" : "") + (SUCCEEDED(result) && change ? ",\"change\":[" + num(change->acpStart) +
        "," + num(change->acpOldEnd) + "," + num(change->acpNewEnd) + "]" : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_InsertEmbeddedAtSelection(Store* self, DWORD flags, IDataObject* object, LONG* start, LONG* end, TS_TEXTCHANGE* change) {
    HRESULT result = orig<decltype(&S_InsertEmbeddedAtSelection)>(self, InsertEmbeddedAtSelection)(self, flags, object, start, end, change);
    emit("InsertEmbeddedAtSelection", hr(result));
    return result;
}
std::string ids(ULONG count, const TS_ATTRID* attributes) {
    std::string out = "[";
    for (ULONG i = 0; attributes && i < count; ++i) out += (i ? "," : "") + guid(attributes[i]);
    return out + "]";
}
HRESULT STDMETHODCALLTYPE S_RequestSupportedAttrs(Store* self, DWORD flags, ULONG count, const TS_ATTRID* attributes) {
    HRESULT result = orig<decltype(&S_RequestSupportedAttrs)>(self, RequestSupportedAttrs)(self, flags, count, attributes);
    emit("RequestSupportedAttrs", "\"flags\":" + num(flags) + ",\"ids\":" + ids(count, attributes) + "," + hr(result));
    return result;
}
HRESULT STDMETHODCALLTYPE S_RequestAttrsAtPosition(Store* self, LONG at, ULONG count, const TS_ATTRID* attributes, DWORD flags) {
    HRESULT result = orig<decltype(&S_RequestAttrsAtPosition)>(self, RequestAttrsAtPosition)(self, at, count, attributes, flags);
    emit("RequestAttrsAtPosition", "\"at\":" + num(at) + ",\"flags\":" + num(flags) + ",\"ids\":" + ids(count, attributes) + "," + hr(result));
    return result;
}
HRESULT STDMETHODCALLTYPE S_RequestAttrsTransitioningAtPosition(Store* self, LONG at, ULONG count, const TS_ATTRID* attributes, DWORD flags) {
    HRESULT result = orig<decltype(&S_RequestAttrsTransitioningAtPosition)>(self, RequestAttrsTransitioningAtPosition)(self, at, count, attributes, flags);
    emit("RequestAttrsTransitioningAtPosition", "\"at\":" + num(at) + ",\"ids\":" + ids(count, attributes) + "," + hr(result));
    return result;
}
HRESULT STDMETHODCALLTYPE S_FindNextAttrTransition(Store* self, LONG start, LONG halt, ULONG count, const TS_ATTRID* attributes,
                                                   DWORD flags, LONG* next, BOOL* found, LONG* offset) {
    HRESULT result = orig<decltype(&S_FindNextAttrTransition)>(self, FindNextAttrTransition)(self, start, halt, count, attributes, flags, next, found, offset);
    emit("FindNextAttrTransition", "\"start\":" + num(start) + ",\"halt\":" + num(halt) + ",\"ids\":" + ids(count, attributes) +
        "," + hr(result) + (SUCCEEDED(result) && next && found ? ",\"answer\":[" + num(*next) + "," + num(*found) + "]" : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_RetrieveRequestedAttrs(Store* self, ULONG count, TS_ATTRVAL* values, ULONG* fetched) {
    HRESULT result = orig<decltype(&S_RetrieveRequestedAttrs)>(self, RetrieveRequestedAttrs)(self, count, values, fetched);
    std::string got = "[";
    for (ULONG i = 0; SUCCEEDED(result) && values && fetched && i < *fetched; ++i) {
        const VARIANT& v = values[i].varValue;
        std::string value = v.vt == VT_I4 ? num(v.lVal) : v.vt == VT_BOOL ? num(v.boolVal ? 1 : 0)
                          : v.vt == VT_BSTR ? quote(utf8(v.bstrVal, static_cast<int>(SysStringLen(v.bstrVal))))
                          : v.vt == VT_EMPTY ? "null" : "\"vt " + num(v.vt) + "\"";
        got += (i ? "," : "") + std::string("[") + guid(values[i].idAttr) + "," + value + "]";
    }
    emit("RetrieveRequestedAttrs", "\"count\":" + num(count) + "," + hr(result) + ",\"answer\":" + got + "]");
    return result;
}
HRESULT STDMETHODCALLTYPE S_GetEndACP(Store* self, LONG* end) {
    HRESULT result = orig<decltype(&S_GetEndACP)>(self, GetEndACP)(self, end);
    emit("GetEndACP", hr(result) + (SUCCEEDED(result) && end ? ",\"answer\":" + num(*end) : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_GetActiveView(Store* self, TsViewCookie* view) {
    HRESULT result = orig<decltype(&S_GetActiveView)>(self, GetActiveView)(self, view);
    emit("GetActiveView", hr(result) + (SUCCEEDED(result) && view ? ",\"answer\":" + num(*view) : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_GetACPFromPoint(Store* self, TsViewCookie view, const POINT* point, DWORD flags, LONG* acp) {
    HRESULT result = orig<decltype(&S_GetACPFromPoint)>(self, GetACPFromPoint)(self, view, point, flags, acp);
    emit("GetACPFromPoint", (point ? "\"point\":[" + num(point->x) + "," + num(point->y) + "]," : std::string()) +
        "\"flags\":" + num(flags) + "," + hr(result) + (SUCCEEDED(result) && acp ? ",\"answer\":" + num(*acp) : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_GetTextExt(Store* self, TsViewCookie view, LONG start, LONG end, RECT* box, BOOL* clipped) {
    HRESULT result = orig<decltype(&S_GetTextExt)>(self, GetTextExt)(self, view, start, end, box, clipped);
    emit("GetTextExt", "\"start\":" + num(start) + ",\"end\":" + num(end) + "," + hr(result) +
        (SUCCEEDED(result) && box ? ",\"answer\":" + rect(*box) : "") +
        (SUCCEEDED(result) && clipped ? ",\"clipped\":" + num(*clipped) : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_GetScreenExt(Store* self, TsViewCookie view, RECT* box) {
    HRESULT result = orig<decltype(&S_GetScreenExt)>(self, GetScreenExt)(self, view, box);
    emit("GetScreenExt", hr(result) + (SUCCEEDED(result) && box ? ",\"answer\":" + rect(*box) : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE S_GetWnd(Store* self, TsViewCookie view, HWND* window) {
    HRESULT result = orig<decltype(&S_GetWnd)>(self, GetWnd)(self, view, window);
    emit("GetWnd", hr(result));
    return result;
}

void watch_store(IUnknown* store, bool acp2) {
    struct Hook { int method; void* fn; };
    const Hook hooks[] = {
        {AdviseSink, reinterpret_cast<void*>(&S_AdviseSink)},
        {RequestLock, reinterpret_cast<void*>(&S_RequestLock)},
        {GetStatus, reinterpret_cast<void*>(&S_GetStatus)},
        {QueryInsert, reinterpret_cast<void*>(&S_QueryInsert)},
        {GetSelection, reinterpret_cast<void*>(&S_GetSelection)},
        {SetSelection, reinterpret_cast<void*>(&S_SetSelection)},
        {GetText, reinterpret_cast<void*>(&S_GetText)},
        {SetText, reinterpret_cast<void*>(&S_SetText)},
        {QueryInsertEmbedded, reinterpret_cast<void*>(&S_QueryInsertEmbedded)},
        {InsertTextAtSelection, reinterpret_cast<void*>(&S_InsertTextAtSelection)},
        {InsertEmbeddedAtSelection, reinterpret_cast<void*>(&S_InsertEmbeddedAtSelection)},
        {RequestSupportedAttrs, reinterpret_cast<void*>(&S_RequestSupportedAttrs)},
        {RequestAttrsAtPosition, reinterpret_cast<void*>(&S_RequestAttrsAtPosition)},
        {RequestAttrsTransitioningAtPosition, reinterpret_cast<void*>(&S_RequestAttrsTransitioningAtPosition)},
        {FindNextAttrTransition, reinterpret_cast<void*>(&S_FindNextAttrTransition)},
        {RetrieveRequestedAttrs, reinterpret_cast<void*>(&S_RetrieveRequestedAttrs)},
        {GetEndACP, reinterpret_cast<void*>(&S_GetEndACP)},
        {GetActiveView, reinterpret_cast<void*>(&S_GetActiveView)},
        {GetACPFromPoint, reinterpret_cast<void*>(&S_GetACPFromPoint)},
        {GetTextExt, reinterpret_cast<void*>(&S_GetTextExt)},
        {GetScreenExt, reinterpret_cast<void*>(&S_GetScreenExt)},
        {GetWnd, reinterpret_cast<void*>(&S_GetWnd)},
    };
    for (const auto& hook : hooks) {
        if (acp2 && hook.method == GetWnd) continue;
        patch(store, 3 + hook.method, hook.method, hook.fn);
    }
}

// ---- The composition, as its owner (the store) is told.

HRESULT STDMETHODCALLTYPE O_OnStart(ITfContextOwnerCompositionSink* self, ITfCompositionView* view, BOOL* ok) {
    emit("Owner.OnStartComposition", "\"range\":" + composition(view));
    HRESULT result;
    {
        Depth depth;
        result = orig<decltype(&O_OnStart)>(self, OwnerOnStart)(self, view, ok);
    }
    emit("Owner.OnStartComposition.end", hr(result) + (ok ? ",\"ok\":" + num(*ok) : ""));
    return result;
}
HRESULT STDMETHODCALLTYPE O_OnUpdate(ITfContextOwnerCompositionSink* self, ITfCompositionView* view, ITfRange* range) {
    emit("Owner.OnUpdateComposition", "\"range\":" + composition(view) + ",\"new\":" + range_of(range));
    Depth depth;
    return orig<decltype(&O_OnUpdate)>(self, OwnerOnUpdate)(self, view, range);
}
HRESULT STDMETHODCALLTYPE O_OnEnd(ITfContextOwnerCompositionSink* self, ITfCompositionView* view) {
    emit("Owner.OnEndComposition", "\"range\":" + composition(view));
    Depth depth;
    return orig<decltype(&O_OnEnd)>(self, OwnerOnEnd)(self, view);
}

// ---- What the app does of the framework.

HRESULT STDMETHODCALLTYPE T_Terminate(ITfContextOwnerCompositionServices* self, ITfCompositionView* view) {
    emit("App.TerminateComposition", "\"range\":" + composition(view));
    Depth depth;
    return orig<decltype(&T_Terminate)>(self, ServicesTerminate)(self, view);
}
HRESULT STDMETHODCALLTYPE T_SetFocus(ITfThreadMgr* self, ITfDocumentMgr* document) {
    emit("App.SetFocus", "\"document\":" + num(reinterpret_cast<long long>(document)));
    Depth depth;
    return orig<decltype(&T_SetFocus)>(self, ThreadSetFocus)(self, document);
}
HRESULT STDMETHODCALLTYPE T_AssociateFocus(ITfThreadMgr* self, HWND window, ITfDocumentMgr* document, ITfDocumentMgr** previous) {
    emit("App.AssociateFocus", "\"document\":" + num(reinterpret_cast<long long>(document)));
    Depth depth;
    return orig<decltype(&T_AssociateFocus)>(self, ThreadAssociateFocus)(self, window, document, previous);
}

HRESULT STDMETHODCALLTYPE D_CreateContext(ITfDocumentMgr* self, TfClientId client, DWORD flags, IUnknown* store,
                                          ITfContext** context, TfEditCookie* cookie) {
    // A store may be either or both: the framework asks for ACP2 first.
    std::string kinds;
    IUnknown* watched = nullptr;
    if (store && SUCCEEDED(store->QueryInterface(kTextStoreACP2, reinterpret_cast<void**>(&watched))) && watched) {
        kinds += "\"ITextStoreACP2\"";
        watch_store(watched, true);
        watched->Release();
    }
    watched = nullptr;
    if (store && SUCCEEDED(store->QueryInterface(IID_ITextStoreACP, reinterpret_cast<void**>(&watched))) && watched) {
        kinds += std::string(kinds.empty() ? "" : ",") + "\"ITextStoreACP\"";
        watch_store(watched, false);
        watched->Release();
    }
    emit("App.CreateContext", "\"store\":[" + kinds + "],\"flags\":" + num(flags) +
        ",\"document\":" + num(reinterpret_cast<long long>(self)));
    ITfContextOwnerCompositionSink* owner = nullptr;
    if (store && SUCCEEDED(store->QueryInterface(IID_ITfContextOwnerCompositionSink, reinterpret_cast<void**>(&owner))) && owner) {
        patch(owner, 3, OwnerOnStart, reinterpret_cast<void*>(&O_OnStart));
        patch(owner, 4, OwnerOnUpdate, reinterpret_cast<void*>(&O_OnUpdate));
        patch(owner, 5, OwnerOnEnd, reinterpret_cast<void*>(&O_OnEnd));
        owner->Release();
    }
    HRESULT result = orig<decltype(&D_CreateContext)>(self, DocCreateContext)(self, client, flags, store, context, cookie);
    if (SUCCEEDED(result) && context && *context) {
        ITfContextOwnerCompositionServices* services = nullptr;
        if (SUCCEEDED((*context)->QueryInterface(IID_ITfContextOwnerCompositionServices, reinterpret_cast<void**>(&services))) && services) {
            patch(services, 7, ServicesTerminate, reinterpret_cast<void*>(&T_Terminate));
            services->Release();
        }
    }
    return result;
}

}  // namespace

// Patch the framework's document manager and thread manager on this thread
// (COM initialized, apartment-threaded): 1 when watching.
extern "C" __declspec(dllexport) int spy_install() {
    LARGE_INTEGER frequency;
    QueryPerformanceFrequency(&frequency);
    g_frequency = static_cast<double>(frequency.QuadPart);
    wchar_t path[MAX_PATH];
    if (g_file == INVALID_HANDLE_VALUE && GetEnvironmentVariableW(L"TSF_SPY_LOG", path, MAX_PATH)) {
        g_file = CreateFileW(path, FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr, OPEN_ALWAYS,
                             FILE_ATTRIBUTE_NORMAL, nullptr);
    }
    // The app's apartment if it has one (S_FALSE, or RPC_E_CHANGED_MODE for
    // a multithreaded one), else a single-threaded one kept for it.
    HRESULT com = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    ITfThreadMgr* thread = nullptr;
    if (FAILED(CoCreateInstance(CLSID_TF_ThreadMgr, nullptr, CLSCTX_INPROC_SERVER, IID_ITfThreadMgr,
                                reinterpret_cast<void**>(&thread))) || !thread) {
        emit("spy_install", "\"error\":\"no thread manager\",\"com\":" + hr(com).substr(5));
        return 0;
    }
    // A document manager of the thread's (one class: patching its methods
    // patches every one's), made before the app activates the framework if
    // need be, by activating it a moment.
    ITfDocumentMgr* document = nullptr;
    bool ok = SUCCEEDED(thread->CreateDocumentMgr(&document)) && document;
    if (!ok) {
        TfClientId client = 0;
        if (SUCCEEDED(thread->Activate(&client))) {
            ok = SUCCEEDED(thread->CreateDocumentMgr(&document)) && document;
            thread->Deactivate();
        }
    }
    if (ok) {
        patch(document, 3, DocCreateContext, reinterpret_cast<void*>(&D_CreateContext));
        document->Release();
    }
    patch(thread, 8, ThreadSetFocus, reinterpret_cast<void*>(&T_SetFocus));
    patch(thread, 9, ThreadAssociateFocus, reinterpret_cast<void*>(&T_AssociateFocus));
    thread->Release();
    emit("spy_install", std::string(ok ? "\"watching\":true" : "\"error\":\"no document manager\"") +
        ",\"com\":" + hr(com).substr(5));
    return ok ? 1 : 0;
}

BOOL WINAPI DllMain(HINSTANCE, DWORD, LPVOID) { return TRUE; }
