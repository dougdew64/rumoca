"""`snap`: write the debugger's current stop to a file Claude can read.

Loaded by the "Step through Instantiate" launch configs (`.vscode/launch.json`).
At any stop, type `snap` in the Debug Console; and `show <variable>` (e.g. `show
class.name`, `show comp.name`, `show ctx.mod_env`) prints a name, string, token,
expression or modification map readably, where the Variables pane cannot.
The file is overwritten each time:

    hrw/.hrw-bridge/debug-stop.txt

It holds the frame (function, file, line), the call stack, the source around the
line, and the frame's variables, so a question asked at a stop is answered from
what the debugger shows rather than from a reading of the code.
"""

import os
import re

import lldb

OUT = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    ".hrw-bridge",
    "debug-stop.txt",
)


def _model_source(target):
    """The walk's model text: the file given on the command line, else the example's MODEL."""
    info = target.GetLaunchInfo()
    args = [info.GetArgumentAtIndex(i) for i in range(info.GetNumArguments())]
    if len(args) == 2:
        try:
            with open(args[0], encoding="utf-8") as f:
                return f.read()
        except OSError:
            return ""
    here = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    with open(os.path.join(here, "examples", "instantiate_walk.rs"), encoding="utf-8") as f:
        text = f.read()
    return text.split('const MODEL: &str = "\\\n', 1)[1].split('";', 1)[0]


def _raw(v):
    return v.GetNonSyntheticValue() if v.IsSynthetic() else v


def _field(v, *names):
    for n in names:
        v = _raw(v).GetChildMemberWithName(n)
    return _raw(v)


def _vec(v):
    """A Rust Vec's elements, read from its raw layout (no formatters needed)."""
    v = _raw(v)
    n = _field(v, "len").GetValueAsUnsigned()
    ptr = _field(v, "buf", "inner", "ptr", "pointer", "pointer").GetValueAsUnsigned()
    t = v.GetType().GetTemplateArgumentType(0)
    size = t.GetByteSize()
    return [v.CreateValueFromAddress("[%d]" % i, ptr + i * size, t) for i in range(n)]


def _str(v):
    """A Rust String's text."""
    v = _raw(v)
    vec = _field(v, "vec")
    n = _field(vec, "len").GetValueAsUnsigned()
    if n == 0:
        return ""
    ptr = _field(vec, "buf", "inner", "ptr", "pointer", "pointer").GetValueAsUnsigned()
    err = lldb.SBError()
    data = v.GetProcess().ReadMemory(ptr, n, err)
    return data.decode("utf-8", "replace") if err.Success() else "?"


def _qname(q):
    return ".".join(_str(_field(part, "__0")) for part in _vec(_field(q, "parts")))


def _variant(v):
    """A Rust enum's active variant payload, chosen by its discriminant (raw DWARF layout)."""
    v = _raw(v)
    vs = v.GetChildMemberWithName("$variants$")
    if not vs.IsValid():
        return v
    kids = [vs.GetChildAtIndex(i) for i in range(vs.GetNumChildren())]
    discr = None
    for k in kids:
        d = k.GetChildMemberWithName("$discr$")
        if d.IsValid():
            discr = d.GetValueAsUnsigned()
            break
    chosen = None
    for k in kids:
        if discr is not None and k.GetName() == "$variant$%d" % discr:
            chosen = k
    if chosen is None:
        chosen = next((k for k in kids if k.GetName() == "$variant$"), None)
    if chosen is None:
        return None
    return _raw(chosen.GetChildMemberWithName("value"))


def _source_text(expr, src):
    """The source text an expression came from, by its span (byte offsets into the model)."""
    payload = _variant(expr)
    if payload is None:
        return "?"
    span = payload.GetChildMemberWithName("span")
    if not span.IsValid() or not src:
        return "?"
    a = _field(span, "start", "__0").GetValueAsUnsigned()
    b = _field(span, "end", "__0").GetValueAsUnsigned()
    return "%r (model line %d)" % (src[a:b], src.count("\n", 0, a) + 1)


def _mod_map(m, src):
    rows = []
    for e in _vec(_field(m, "core", "entries")):
        v = _field(e, "value")
        some = _variant(_field(v, "source_scope"))
        q = some.GetChildMemberWithName("__0") if some is not None else None
        if q is None or not q.IsValid():
            where = "scope: none"
        else:
            parts = _qname(q)
            where = "written in: " + (parts if parts else "the model being compiled")
        rows.append("    %-8s = %-28s %s" % (_qname(_field(e, "key")), _source_text(_field(v, "value"), src), where))
    return "\n".join(rows) if rows else "    (empty)"

def _var_line(v, src):
    """One line per variable: name, type, and a short value. Never expands a whole
    structure: with VS Code's Rust formatters active, a deep dump of `tree` or `ctx`
    runs for minutes (found 2026-12-05), so only scalars and a few names are shown."""
    raw = _raw(v)
    name, typ = raw.GetName(), raw.GetType().GetName()
    val = raw.GetValue() or ""
    extra = ""
    try:
        if name == "comp":
            extra = "name = %r" % _str(_field(raw.Dereference(), "name"))
        elif name == "instance_id":
            extra = "= %d" % _field(raw, "__0").GetValueAsUnsigned()
        elif name in ("owner_component_id", "reserved_instance_id"):
            p = _variant(raw)
            q = p.GetChildMemberWithName("__0") if p is not None else None
            extra = "= Some(%d)" % _field(q, "__0").GetValueAsUnsigned() if q is not None and q.IsValid() else "= None"
        elif name == "class":
            extra = "name = %r" % _arcstr(_field(raw.Dereference(), "name", "text"))
        elif name in ("binding", "binding_from_modification") and typ.startswith("core::option::Option<rumoca_ir_ast::nodes::Expression"):
            extra = "= " + _optexpr(raw, src)
    except Exception as e:  # a summary must never stop the snap
        extra = "(unreadable: %s)" % e
    short = typ if len(typ) <= 70 else typ[:67] + "..."
    return "  %-34s %-70s %s %s" % (name, short, ("= " + val) if val and not val.startswith("0x") else "", extra)


def _optexpr(v, src):
    payload = _variant(v)
    q = payload.GetChildMemberWithName("__0") if payload is not None else None
    if q is None or not q.IsValid():
        return "None"
    return "Some(" + _source_text(q, src) + ")"


def snap(debugger, command, result, internal_dict):
    target = debugger.GetSelectedTarget()
    frame = target.GetProcess().GetSelectedThread().GetSelectedFrame()
    entry = frame.GetLineEntry()
    path = os.path.join(entry.GetFileSpec().GetDirectory() or "", entry.GetFileSpec().GetFilename() or "")
    line = entry.GetLine()
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    out = open(OUT, "w", encoding="utf-8")

    def section(text):
        out.write(text + "\n")
        out.flush()

    section("### stopped in\n%s\n%s:%d\n" % (frame.GetFunctionName(), path, line))
    try:
        with open(path, encoding="utf-8") as srcfile:
            lines = srcfile.read().splitlines()
        lo, hi = max(1, line - 10), min(len(lines), line + 10)
        section("### source\n" + "\n".join(
            ("-> " if n == line else "   ") + "%5d  %s" % (n, lines[n - 1]) for n in range(lo, hi + 1)
        ) + "\n")
    except OSError as e:
        section("### source\n(unreadable: %s)\n" % e)
    thread = frame.GetThread()
    stack = []
    for i in range(min(thread.GetNumFrames(), 12)):
        f = thread.GetFrameAtIndex(i)
        le = f.GetLineEntry()
        stack.append("%s#%d %s  (%s:%d)" % ("* " if f.GetFrameID() == frame.GetFrameID() else "  ", i,
                                             f.GetFunctionName(), le.GetFileSpec().GetFilename(), le.GetLine()))
    section("### call stack (innermost first)\n" + "\n".join(stack) + "\n")
    src = _model_source(target)
    for label, path_ in (
        ("the map (ctx.mod_env.active)", "ctx->mod_env.active"),
        ("the map (mod_env.active)", "mod_env->active"),
        ("the snapshot (mod_env_snapshot)", "mod_env_snapshot"),
    ):
        m = frame.GetValueForVariablePath(path_)
        if m.IsValid() and m.GetError().Success():
            try:
                section("### " + label + "\n" + _mod_map(m, src) + "\n")
            except Exception as e:
                section("### " + label + "\n(unreadable: %s)\n" % e)
    rows = [_var_line(v, src) for v in frame.GetVariables(True, True, False, True)]
    section("### variables (name, type, short value)\n" + "\n".join(rows) + "\n")
    out.close()
    result.AppendMessage("snap: wrote " + OUT)


def _arcstr(v):
    """An `Arc<str>`'s text (a Token's `text`). CodeLLDB shows only its counts."""
    p = _field(v, "ptr", "pointer")
    n = _field(p, "length").GetValueAsUnsigned()
    data = _field(p, "data_ptr").Dereference().GetChildMemberWithName("data")
    addr = data.GetLoadAddress()
    if n == 0:
        return ""
    err = lldb.SBError()
    raw = v.GetProcess().ReadMemory(addr, n, err)
    return raw.decode("utf-8", "replace") if err.Success() else "?"


def _resolve(frame, path):
    """A variable path as typed: `class.name` works although `class` is a pointer."""
    tries = [path, path.replace(".", "->", 1), path.replace(".", "->")]
    for t in tries:
        v = frame.GetValueForVariablePath(t)
        if v.IsValid() and v.GetError().Success():
            return v
    return None


def _show(v, src):
    raw = _raw(v)
    t = raw.GetType()
    if t.IsPointerType():
        raw = _raw(raw.Dereference())
        t = raw.GetType()
    name = t.GetName()
    if name.startswith("alloc::sync::Arc<"):
        return repr(_arcstr(raw))
    if name == "rumoca_core::ir_primitives::Token":
        return repr(_arcstr(_field(raw, "text")))
    if name == "alloc::string::String":
        return repr(_str(raw))
    if name.endswith("::QualifiedName"):
        return repr(_qname(raw))
    if name == "rumoca_ir_ast::nodes::Name":
        return repr(".".join(_arcstr(_field(tok, "text")) for tok in _vec(_field(raw, "name"))))
    if name.endswith("::ModificationEnvironment"):
        return "\n" + _mod_map(_field(raw, "active"), src)
    if name.startswith("indexmap::map::IndexMap<rumoca_ir_ast::instance::QualifiedName, rumoca_ir_ast::instance::ModificationValue"):
        return "\n" + _mod_map(raw, src)
    if name == "rumoca_core::ir_primitives::InstanceId":
        return str(_field(raw, "__0").GetValueAsUnsigned())
    if name == "core::option::Option<rumoca_core::ir_primitives::InstanceId>":
        p = _variant(raw)
        q = p.GetChildMemberWithName("__0") if p is not None else None
        return "Some(%d)" % _field(q, "__0").GetValueAsUnsigned() if q is not None and q.IsValid() else "None"
    if name.startswith("core::option::Option<rumoca_ir_ast::nodes::Expression"):
        return _optexpr(raw, src)
    if name == "rumoca_ir_ast::nodes::Expression":
        return _source_text(raw, src)
    if name == "rumoca_ir_ast::nodes::ClassDef" or name == "rumoca_ir_ast::nodes::Component":
        return repr(_show(_field(raw, "name"), src).strip("'\"")) + "  (its name)"
    return raw.GetValue() or raw.GetSummary() or "(no short form for %s; expand it in the Variables pane)" % name


def show(debugger, command, result, internal_dict):
    target = debugger.GetSelectedTarget()
    frame = target.GetProcess().GetSelectedThread().GetSelectedFrame()
    path = command.strip()
    v = _resolve(frame, path)
    if v is None:
        result.AppendMessage("show: no variable %r at this stop" % path)
        return
    try:
        result.AppendMessage("%s = %s" % (path, _show(v, _model_source(target))))
    except Exception as e:
        result.AppendMessage("show: could not read %r: %s" % (path, e))


def __lldb_init_module(debugger, internal_dict):
    debugger.HandleCommand("command script add -o -f lldb_snap.snap snap")
    debugger.HandleCommand("command script add -o -f lldb_snap.show show")
