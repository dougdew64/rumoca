"""Drives the debugger for live_proof.sh: stop at every step, wait, go on."""

import os
import sys
import time

import lldb


def run(debugger, *_):
    target = debugger.GetSelectedTarget()
    anchor = target.BreakpointCreateByName("live_trace_breakpoint", "live_proof")
    if anchor.GetNumLocations() == 0:
        anchor = target.BreakpointCreateByRegex("live_trace::live_trace_breakpoint")
    print(f"anchor: {anchor.GetNumLocations()} location(s)", file=sys.stderr, flush=True)
    debugger.SetAsync(False)
    info = lldb.SBLaunchInfo([os.environ["MODEL"]])
    info.SetEnvironmentEntries([f"{k}={v}" for k, v in os.environ.items()], True)
    error = lldb.SBError()
    process = target.Launch(info, error)
    if error.Fail():
        print(f"launch: {error}", file=sys.stderr)
        return
    stops = 0
    while process.GetState() == lldb.eStateStopped:
        thread = process.GetSelectedThread()
        if thread.GetStopReason() != lldb.eStopReasonBreakpoint:
            print(f"unexpected stop: {thread.GetStopDescription(200)}", file=sys.stderr)
            print(thread.GetFrameAtIndex(0), file=sys.stderr, flush=True)
            process.Kill()
            return
        print(f"stop {stops}", file=sys.stderr, flush=True)
        # One long freeze, then short ones.
        time.sleep(float(os.environ.get("LONG", "90")) if stops == 3 else 0.4)
        stops += 1
        process.Continue()
    print(f"exit {process.GetExitStatus()} after {stops} stops", file=sys.stderr, flush=True)
