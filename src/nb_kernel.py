# Turbine's notebook kernel helper: runs cells for a notebook window and
# says what they print, line by line as JSON on stdout. With Jupyter
# (jupyter_client) any kernel the notebook names; without it, Python in
# this process (a plain namespace, matplotlib figures as PNGs).
#
#   in:  {"op": "run", "cell": 3, "code": "..."} | {"op": "interrupt"}
#        | {"op": "restart"} | {"op": "shutdown"}
#   out: {"type": "ready", "mode": "jupyter" | "plain", "pid"} | {"type": "fatal", "text"}
#        | {"cell", "type": "count", "count"} | {"cell", "type": "stream", "name", "text"}
#        | {"cell", "type": "execute_result" | "display_data", "data"}
#        | {"cell", "type": "error", "ename", "evalue", "traceback"}
#        | {"cell", "type": "clear"} | {"cell", "type": "done"} | {"type": "restarted"}
import json
import os
import sys
import threading

KERNEL = sys.argv[1] if len(sys.argv) > 1 else "python3"
CWD = sys.argv[2] if len(sys.argv) > 2 else None
lock = threading.Lock()
# (The real stdout: a cell's prints are redirected while it runs.)
REAL = sys.stdout


def out(m):
    with lock:
        REAL.write(json.dumps(m) + "\n")
        REAL.flush()


def jupyter():
    from jupyter_client.manager import KernelManager

    km = KernelManager(kernel_name=KERNEL)
    km.start_kernel(cwd=CWD)
    kc = km.client()
    kc.start_channels()
    kc.wait_for_ready(timeout=60)
    out({"type": "ready", "mode": "jupyter", "pid": os.getpid()})
    pending = {}

    def iopub():
        while True:
            try:
                msg = kc.get_iopub_msg(timeout=0.5)
            except Exception:
                continue
            cell = pending.get(msg["parent_header"].get("msg_id"))
            if cell is None:
                continue
            t, c = msg["msg_type"], msg["content"]
            if t == "stream":
                out({"cell": cell, "type": "stream", "name": c["name"], "text": c["text"]})
            elif t in ("execute_result", "display_data", "update_display_data"):
                out({"cell": cell, "type": "display_data" if t != "execute_result" else t, "data": c.get("data", {})})
            elif t == "error":
                out({"cell": cell, "type": "error", "ename": c["ename"], "evalue": c["evalue"], "traceback": c["traceback"]})
            elif t == "execute_input":
                out({"cell": cell, "type": "count", "count": c.get("execution_count")})
            elif t == "clear_output":
                out({"cell": cell, "type": "clear"})
            elif t == "status" and c.get("execution_state") == "idle":
                pending.pop(msg["parent_header"].get("msg_id"), None)
                out({"cell": cell, "type": "done"})

    threading.Thread(target=iopub, daemon=True).start()
    for line in sys.stdin:
        m = json.loads(line)
        op = m.get("op")
        if op == "run":
            pending[kc.execute(m["code"])] = m["cell"]
        elif op == "interrupt":
            km.interrupt_kernel()
        elif op == "restart":
            km.restart_kernel()
            out({"type": "restarted"})
        elif op == "shutdown":
            break
    km.shutdown_kernel(now=True)


def plain():
    import ast
    import contextlib
    import io
    import linecache
    import traceback

    try:
        import matplotlib

        matplotlib.use("Agg")
    except Exception:
        pass
    out({"type": "ready", "mode": "plain", "pid": os.getpid()})
    ns = {"__name__": "__main__"}
    n = 0

    class Live(io.TextIOBase):
        def __init__(self, cell, name):
            self.cell, self.name = cell, name

        def write(self, s):
            if s:
                out({"cell": self.cell, "type": "stream", "name": self.name, "text": s})
            return len(s)

    def figures(cell):
        try:
            import base64
            import matplotlib.pyplot as plt

            for num in plt.get_fignums():
                buf = io.BytesIO()
                plt.figure(num).savefig(buf, format="png", bbox_inches="tight")
                out({"cell": cell, "type": "display_data", "data": {"image/png": base64.b64encode(buf.getvalue()).decode()}})
            plt.close("all")
        except Exception:
            pass

    for line in sys.stdin:
        m = json.loads(line)
        op = m.get("op")
        if op == "restart":
            ns, n = {"__name__": "__main__"}, 0
            out({"type": "restarted"})
            continue
        if op == "shutdown":
            break
        if op != "run":
            continue
        n += 1
        cell = m["cell"]
        out({"cell": cell, "type": "count", "count": n})
        # Each run gets its own file name, with its source in linecache, so
        # tracebacks show the cell's lines (and an older cell's function
        # still shows its own).
        name = f"<cell {n}>"
        code = m["code"]
        linecache.cache[name] = (len(code), None, code.splitlines(True), name)
        try:
            tree = ast.parse(code, name)
            last = None
            if tree.body and isinstance(tree.body[-1], ast.Expr):
                last = ast.Expression(tree.body.pop().value)
            with contextlib.redirect_stdout(Live(cell, "stdout")), contextlib.redirect_stderr(Live(cell, "stderr")):
                exec(compile(tree, name, "exec"), ns)
                val = eval(compile(last, name, "eval"), ns) if last else None
            figures(cell)
            if val is not None:
                out({"cell": cell, "type": "execute_result", "data": {"text/plain": repr(val)}})
        except KeyboardInterrupt:
            out({"cell": cell, "type": "error", "ename": "KeyboardInterrupt", "evalue": "", "traceback": ["KeyboardInterrupt"]})
        except BaseException as e:
            # Drop this helper's own frames: start at the first cell frame.
            tb = e.__traceback__
            while tb is not None and not tb.tb_frame.f_code.co_filename.startswith("<cell "):
                tb = tb.tb_next
            lines = traceback.format_exception(type(e), e, tb)
            out({"cell": cell, "type": "error", "ename": type(e).__name__, "evalue": str(e), "traceback": [t.rstrip("\n") for t in lines]})
        out({"cell": cell, "type": "done"})


try:
    import jupyter_client  # noqa: F401

    have_jupyter = True
except Exception:
    have_jupyter = False

if have_jupyter:
    try:
        jupyter()
        sys.exit(0)
    except Exception as e:
        if not KERNEL.startswith("python"):
            out({"type": "fatal", "text": f"Couldn't start the {KERNEL} kernel: {e}"})
            sys.exit(1)
elif not KERNEL.startswith("python"):
    out({"type": "fatal", "text": f"The {KERNEL} kernel needs Jupyter: pip install jupyter_client (and the kernel)"})
    sys.exit(1)
plain()
