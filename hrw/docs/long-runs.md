# Runbook — the long runs

**Purpose:** copy-paste commands for the MSL survey and the fidelity sweep, what to watch,
how to resume, and what each abort verdict means.
**Status:** procedure. Follow it; do not re-derive it.
**Read when:** about to start either long run. **Never run the fidelity sweep unbounded** —
an unbounded run took Doug's machine down on 2026-07-31.

**Copy-paste procedures for the two runs that take minutes to hours.** Written to be used
without re-deriving anything. *Why* each precaution exists is at the end of this page,
[*Why the checks look the way they do*](#why-the-checks-look-the-way-they-do--the-testing-architecture);
the rest is the *how*.

| Run | Cost | When |
|---|---|---|
| [MSL survey](#the-msl-survey) | ~11 min (6 shards) | after a Rumoca rebase; before an upstream PR |
| [Fidelity sweep](#the-fidelity-sweep) | 2-4 h (serial) | after a rebase; before a PR; when HRW changes how it emits or reads stage JSON |

Full trigger policy: [`fidelity-plan.md`](fidelity-plan.md) § "When these run".

---

## Before either run

**1. Use a standalone terminal.** Press `Win`, type **Windows Terminal** (or **PowerShell**),
open it.

> **Not VS Code's integrated terminal.** It dies with VS Code, and so does anything started
> from it — including a run you meant to leave overnight.

**2. Stop rust-analyzer.** In VS Code: `Ctrl+Shift+P` → **`rust-analyzer: Stop server`**.

> Frees ~5.7 GB here — more than two parallel workers need. **Do not kill the process
> instead**: VS Code treats an unexpected exit as a *crash* and restarts it within seconds,
> so you pay the re-index cost for nothing. The Command Palette stop is *intentional* and is
> not resurrected. Restart afterwards with **`rust-analyzer: Restart server`**.

**3. Build the binaries — `--release`, and do not skip this even if you "just built".**

```powershell
cd C:\Users\dougd\source\repos\rumoca
cargo build -p hrw --release --example survey_msl
cargo build -p hrw --release --example fidelity_msl
```

> **`scripts/measure-fidelity.ps1` runs `target/release/examples/fidelity_msl.exe`**, which `cargo
> test` and a debug build never touch. So a **release** binary can sit stale for days while
> everything else looks green — and it holds compiled-in paths, notably
> `docs/reports/msl-survey.csv`.
>
> This bit on 2026-08-01: moving the reports into `docs/reports/` updated the source and the
> debug build, the whole suite passed, and the *release* binary still carried the old path. The
> next sweep would have died with "run the survey first". **After any change to a compiled-in
> path, rebuild release before running a sweep** — `cargo build` is seconds against a run that
> is hours.

**4. Nothing heavy runs alongside it — including Claude.**

> The watchdog aborts a model when **free RAM drops below 3 GB**, and it samples *during* the
> run. So anything that takes memory while the sweep is going does not merely slow it: it
> **turns green models into `aborted:free-ram` rows**, and the run looks like it found
> something when it found contention.
>
> **`cargo test -p hrw --lib --features slow-tests` is the specific hazard**, because 49 of
> its tests compile test models against the MSL. `cargo build` is the other — and rebuilding an
> example the run is executing fails outright with `LNK1104`, which at least announces itself.
>
> Added 2026-08-03. **Claude must not run the suite, a build, or a survey while a sweep is in
> progress**, and should say so rather than assume the constraint is understood.

---

## The MSL survey

Compiles every MSL model and records outcome plus IR shape. Sharded across processes;
**`Session` is not thread-safe, so parallelism is by process, never by thread.**

```powershell
cd C:\Users\dougd\source\repos\rumoca

# An earlier run's parts must not survive into this one: the merge would read them.
Remove-Item C:\tmp\part-*.csv, C:\tmp\part-*.meta.json -ErrorAction SilentlyContinue

# The run's start, which the merge needs to refuse anything older.
$since = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()

# 6 shards in parallel (~11 min). Adjust 6 to taste; each worker peaks ~1.3 GB.
# One line per statement — see the no-backticks note in the fidelity section below.
$shards = 0..5 | ForEach-Object { Start-Process -NoNewWindow -PassThru -FilePath ".\target\release\examples\survey_msl.exe" -ArgumentList @("--slice", "$_/6", "--rebuild-every", "200", "--out", "C:\tmp\part-$_.csv") }

# Reading .Handle now is what lets .ExitCode be read after the process ends.
$shards | ForEach-Object { $null = $_.Handle }

# Wait on THESE six processes, then say which failed.
$shards | Wait-Process
$shards | Where-Object { $_.ExitCode -ne 0 } | ForEach-Object { Write-Error "shard pid $($_.Id) exited $($_.ExitCode)" }

.\target\release\examples\survey_msl.exe --merge "C:\tmp\part-0.csv,C:\tmp\part-1.csv,C:\tmp\part-2.csv,C:\tmp\part-3.csv,C:\tmp\part-4.csv,C:\tmp\part-5.csv" --since $since --out hrw\docs\reports\msl-survey.csv
```

**Why the wait is on the process handles** *(2026-12-17)*: the recipe used to poll
`Get-Process survey_msl` until none was left, which reads a shard that died at start-up exactly
as one that finished. On 2026-11-06 all six had been dying instantly for three months, and the
merge published the part files an earlier run had left. **The merge now refuses** a part with no
sidecar (a shard writes one when it finishes), a part or sidecar older than `--since`, and a
total that is not the corpus the shards sliced (`survey::merge_refusals`); a refusal writes
nothing and exits non-zero. It cannot see a stale row inside a fresh file, which is why the old
parts are deleted first.

**The model set and every structural column are deterministic** — slicing indexes the sorted
name list and the merge sorts — so a maintainer can regenerate and diff it. **Two columns are
not**, and a diff must exclude them or it reports noise:

| Column | Why it varies | Verified |
|---|---|---|
| `compile_cost` | **wall-clock derived.** Fewer parallel shards means less contention means a model crosses the slow/fast threshold. | 2026-08-01: re-running at **4** shards against the committed **6**-shard artifact moved 16 models, **all `slow` → `fast`** — one direction, which is what load rather than randomness predicts. |
| `message` | **a known Rumoca non-determinism** — a cyclic-dependency chain is reported from a hash-ordered entry point, so the same cycle prints starting at a different member. [`upstream-issues.md`](upstream-issues.md) issue 3. | 6 models, all `StateGraph`-related. |

**So the honest claim is: same models, same structure, same outcomes — not the same bytes.**
*(Corrected 2026-08-01. The previous text promised byte-identity, which is the stronger claim
a maintainer would actually test, and it fails on 22 of 2,626 rows.)*

To diff two surveys meaningfully, drop the two unstable columns:

```powershell
function Get-Stable($p) {
    Import-Csv $p | Select-Object * -ExcludeProperty compile_cost, message |
        ConvertTo-Csv -NoTypeInformation
}
Compare-Object (Get-Stable a.csv) (Get-Stable b.csv)   # no output = agreement
```

On Linux, the same by column name (a `message` can hold commas, so `cut` would split it):

```bash
stable() {
  python3 -c 'import csv, sys
r = csv.DictReader(open(sys.argv[1], newline=""))
cols = [c for c in r.fieldnames if c not in ("compile_cost", "message")]
w = csv.writer(sys.stdout, lineterminator="\n")
w.writerow(cols)
for row in r:
    w.writerow([row[c] for c in cols])' "$1"
}
diff <(stable a.csv) <(stable b.csv) && echo agreement   # no diff = agreement
```

**On Linux, one model per process under the watchdog, inside its own memory-capped scope**
*(2026-11-28)*. **Do not run the six unguarded shards above on Linux.** On 2026-11-28 they took
VS Code down within two minutes: `Modelica.Blocks.Examples.Noise.Utilities.Parts.MotorWithCurrentControl`
(662 equations) grew to about 7 GB in five seconds. The kernel killed only that shard, but it
ran inside VS Code's systemd scope, and **systemd stops a whole scope whose process the kernel
OOM-kills**, VS Code included.

**The memory was HRW's capture, not Rumoca** — found the same day, after this text first said
otherwise. The fork's `preparation_trace` kept every structural analysis's step trace, each step
a full snapshot, and index reduction analyses every candidate it tries: 145 analyses for one
transformer model. With the capture's steps off, Rumoca prepares every one of these models in
under 1 GB; `preparation_trace::StepCapture` now keeps only the steps a caller reads (Source for
the tabs, none for the survey and F2). The guards below stay, because the next large model is
not known in advance. Two defences, both needed:

- **`measure_fidelity --runner survey`** runs `survey_msl --models <one>` per process under the
  sweep's guards. A model it stops still gets a survey row whose `outcome` is the verdict
  (`aborted:proc-ceiling`, `crashed:signal-9` when the scope's cap fires first, `no-row`).
- **`systemd-run --user --scope -p MemoryMax=… -p OOMPolicy=continue`** gives the run its own
  scope, so a kill stays inside it. Keep the drivers' `--max-proc-gb` times their count below
  `MemoryMax`, so the watchdog's verdict comes first.

```bash
cargo build -p hrw --release --example survey_msl --example measure_fidelity
cut -d, -f1 hrw/docs/reports/msl-survey.csv | tail -n +2 | LC_ALL=C sort > all-models.txt
# An earlier run's files must go: a part would be merged, and a profile (mem-*) tells the
# driver its models are already done, so it would skip them and keep the old rows.
rm -f part-*.csv part-*.meta.json mem-*.csv driver-*.log
since=$(date +%s)
systemd-run --user --scope -p MemoryMax=10G -p MemorySwapMax=0 -p OOMPolicy=continue bash -c '
  for i in 0 1 2; do
    target/release/examples/measure_fidelity --runner survey --slice $i/3 --models-file all-models.txt \
      --out part-$i.csv --profile mem-$i.csv --max-proc-gb 3 > driver-$i.log 2>&1 &
  done; wait'
target/release/examples/survey_msl --merge part-0.csv,part-1.csv,part-2.csv --since "$since" --out hrw/docs/reports/msl-survey.csv
```

The merge refuses stale or short parts as on Windows (above), and says which. **One refusal
can be a false alarm here:** each part's sidecar is written by the per-model `survey_msl`
process, so if the watchdog stopped *every* model of a slice, that part has rows and no
sidecar. Read the driver's log before re-running.

The model list comes from the committed survey, so this needs one to exist. **On Windows the unguarded shards carry the
same model**: the hazard is that model, not Linux, though Windows has no scope to stop.

**Since 2026-11-28 the structural columns come from the run that simulates**
(`survey::RunColumns`), so a survey from before that date is not comparable on `structural`,
`index_reduced` or the block columns, and the run costs more: it is the full simulation
preparation, not one analysis.

**Part 2, optional.** The preparation is capped at 800 equations, leaving the largest models
with `structural = skipped:too-large` (`index_reduced` before 2026-11-28). To close that gap
(**hours** — it includes the Spice3 models that once consumed 97 minutes between them):

```powershell
.\target\release\examples\survey_msl.exe --only-skipped --out hrw\docs\reports\msl-survey.csv
```

Part 1 stands alone as a complete report if part 2 never runs; the bound is stated in the
data.

**Part 2 is also the control group for the performance question** (`docs/ideas.md` #54). It
runs exactly the capped models **uncapped, through `Session` directly with no HRW extraction**,
so the difference against HRW's time on the same models is HRW's overhead, cleanly attributed.
Without it, comparing a capped survey against an uncapped HRW path attributes a Rumoca phase
to HRW — which is the error that produced, and required retracting, a "50-170x" figure.

### Watching it

```powershell
# rows so far, across shards
(Get-ChildItem C:\tmp\part-*.csv | ForEach-Object {
    (Get-Content $_ | Measure-Object -Line).Lines - 1 } | Measure-Object -Sum).Sum

# anything the run itself flagged as anomalous
# Anomalies THIS run only. The -Newer guard is not optional — see below.
$since = (Get-Date).AddHours(-6)
Get-ChildItem C:\tmp\part-*.csv.health.log | Where-Object LastWriteTime -gt $since |
    Select-String -Pattern 'ANOMALY'
```

**The time guard on the anomaly check is not decoration.** *(Corrected 2026-08-01 after the
old form was run and every hit it returned was from the previous day.)* Two traps compound:

- **Nothing cleans `C:\tmp\part-*` between runs.** Run 4 shards after a 6-shard run and
  `part-4.*` and `part-5.*` are still yesterday's, with no marker saying so.
- **The old pattern was `part-*.log`, which glob-matches `part-0.csv.health.log` as well as
  orphaned `part-0.log` files that nothing writes any more.** It appeared to work because the
  glob happened to catch the right files — alongside the wrong ones.

The survey writes its health log as **`<out>.health.log`**, i.e. `part-0.csv.health.log`. Match
that name explicitly and filter by time, or delete `C:\tmp\part-*` before starting.

**Never pipe a run through `tail`** — it buffers to EOF, so you see nothing until the end.
Read the CSVs; they are written and flushed per row.

---

## The fidelity sweep

Runs F1–F9 over the corpus, **one model per process**.

> **Never run this unbounded.** An unbounded 53-model run made this machine unusable and
> forced a hard power-cycle (2026-07-31). A session rebuild is *not* a memory bound — only
> process exit is.

```powershell
cd C:\Users\dougd\source\repos\rumoca\hrw

Start-Transcript -Path C:\Users\dougd\rumoca-runs\fid-full.log

.\scripts\measure-fidelity.ps1 -ModelsFile "C:\tmp\all-models.txt" -Out "C:\Users\dougd\rumoca-runs\fid-full.csv" -Profile "C:\Users\dougd\rumoca-runs\fid-full-memory.csv"

Stop-Transcript
```

**On Linux, `tools/measure_fidelity.rs` is the same driver** *(added 2026-11-28)*: the same
guards, verdicts, profile format and resume rules, with the decisions in `src/sweep_watchdog.rs`
where they are tested. It reads `/proc` and refuses to run elsewhere, so the script stays the
Windows driver. Flags are the script's in kebab case (`--models-file`, `--out`, `--profile`,
`--min-free-gb`, `--max-proc-gb`, `--sample-ms`, `--timeout-sec`, `--retry-verdicts`,
`--only-checks`). It also **refuses a `fidelity_msl` older than any `.rs` it is built from**, the
stale-binary trap below, unless given `--allow-stale`. Free RAM is `MemAvailable`, not `MemFree`,
which reads low on a healthy Linux machine because of the page cache.

```bash
cargo build -p hrw --release --example fidelity_msl --example measure_fidelity
cut -d, -f1 hrw/docs/reports/msl-survey.csv | tail -n +2 | sort > all-models.txt
target/release/examples/measure_fidelity --models-file all-models.txt \
  --out fid-full.csv --profile fid-full-memory.csv 2>&1 | tee fid-full.log
```

Every verdict was exercised on real MSL models on 2026-11-28: `ok`, `no-row` (a name that matches
nothing), `aborted:proc-ceiling` (`--max-proc-gb 0.02`), `aborted:timeout` (`--timeout-sec 1`),
the resume, and the stale-runner refusal.

**Build the RELEASE example first**, or the script throws before doing anything:

```powershell
cargo build -p hrw --release --example fidelity_msl
```

**`--release` is not optional and not a performance preference.** The script runs
`target/release/examples/fidelity_msl.exe` and nothing else. On 2026-08-04 a `cargo build -p
hrw --example fidelity_msl` (dev profile) left a **two-day-old release binary** in place, and
the run would have swept 2,626 models with code predating that day's accuracy fixes — the
`throw` is the only thing that caught it. **Check the timestamp** if there is any doubt:

```powershell
Get-Item .\..\target\release\examples\fidelity_msl.exe | Select-Object LastWriteTime
```

Three things that are easy to get wrong:

- **One line per command. No backtick continuations.** *(2026-08-04.)* A backtick at end of
  line is PowerShell's line continuation, and **it does not survive being pasted** out of a
  chat window, a browser, or most editors that reflow. When it is lost, PowerShell runs the
  first line alone and the remaining lines as separate commands — so the script starts with
  **every argument at its default**, silently. That is not a syntax error and produces no
  warning.

  The observed symptom: `-Out`/`-Profile` fell back to `C:\tmp\fid-c.csv` and
  `C:\tmp\fid-memory.csv` from an earlier run, and the script announced **3 models to
  process** instead of 2,626. Doug killed it, correctly. **Every command in this file is now
  a single line**, however long, for that reason.

- **Quote every path.** Not needed today, but a path that later contains a space fails in a
  way that reads as a missing file rather than a quoting mistake.

- **`Start-Transcript`, not `>` or `Tee-Object`.** The script uses `Write-Host`, which does
  not go through the pipeline in PowerShell 5.1, so a redirect captures *nothing*.
- **`-ModelsFile`, not `-Models`.** 2,626 qualified names is ~130,000 characters against a
  Windows command-line cap near 32,000.

**If the corpus list is missing**, regenerate it from the survey:

```powershell
cd C:\Users\dougd\source\repos\rumoca\hrw
Import-Csv docs\reports\msl-survey.csv | Select-Object -ExpandProperty name | Sort-Object | Set-Content -Encoding utf8 C:\tmp\all-models.txt
```

> **This was a `python -c` one-liner until 2026-11-05, and python is not installed on this
> machine.** `python` there resolves to the Microsoft Store shim, which prints an
> installation advert and exits non-zero — so the step fails *before* the hours-long run,
> which is the good direction, but it fails at the moment you are least able to debug it.
> Found while preparing an overnight run. PowerShell is the one interpreter this runbook
> can assume, since every other command here is already PowerShell.

**Interrupted?** Run the identical command again. It resumes from the two CSVs, skips
everything settled, and retries free-RAM aborts. Nothing is lost — rows are flushed as
produced. **No flag is needed for that.**

**Recovering the aborts, on a quieter machine.** Close what is holding memory (Chrome,
rust-analyzer), then:

```powershell
# free-RAM aborts only — the default, no flag required
.\scripts\measure-fidelity.ps1 -ModelsFile "C:\tmp\all-models.txt" -Out "C:\tmp\fid-full.csv" -Profile "C:\tmp\fid-full-memory.csv"

# ALSO retry the timeouts, which are partly environmental
.\scripts\measure-fidelity.ps1 -ModelsFile "C:\tmp\all-models.txt" -Out "C:\tmp\fid-full.csv" -Profile "C:\tmp\fid-full-memory.csv" -RetryVerdicts 'aborted:free-ram','aborted:timeout'
```

**Read the first two lines before running away.** They are printed within seconds of each
other and they answer different questions:

```text
corpus: 2626 model(s); one process each          <- the list parsed
2626 model(s) to process, 0 already done:        <- the work resume decided on
```

**A mismatch between them is the signal that an argument did not bind.** The script prints
them separately for exactly this reason, and the second line is the one that matters.

**Timeouts are worth retrying and are not retried by default**, which looks inconsistent
until you see both reasons. They *are* partly environmental —
`LightningSegmentedTransmissionLine` took **529 s in isolation and 901.7 s during the full
sweep**, 70% slower under contention. But retrying them automatically would burn the entire
900 s timeout on a genuinely unfinishable model on *every* re-run, forever. So: retryable,
by request.

`aborted:proc-ceiling` is never retried — a model that wants more than the ceiling wants it
regardless of what else is running.

### Watching it, from a second window

```powershell
(Get-Content C:\Users\dougd\rumoca-runs\fid-full.csv | Measure-Object -Line).Lines - 1          # models done
Import-Csv C:\Users\dougd\rumoca-runs\fid-full.csv | Where-Object outcome -eq 'violations'      # findings
Import-Csv C:\Users\dougd\rumoca-runs\fid-full-memory.csv | Where-Object verdict -ne 'ok'       # aborts
Import-Csv C:\Users\dougd\rumoca-runs\fid-full-memory.csv | Sort-Object {[int]$_.peak_ws_mb} -Descending |
    Select-Object -First 10                                                # heaviest models
```

### Recovering the aborted models — a second pass

**Run this in the same standalone PowerShell window as the sweep**, not from the editor.
Anything launched from VS Code is a child of the extension host and dies with it.

**1. Close the sweep's transcript**, if it is still open. It finalises the file — a transcript
copied while still open can be missing its tail.

```powershell
Stop-Transcript
```

**2. Snapshot the finalised log** alongside the CSVs already snapshotted.

```powershell
Copy-Item C:/tmp/fid-full.log C:/Users/dougd/rumoca-runs/complete-<stamp>/ -Force
```

**3. Free memory.** Close Chrome; leave rust-analyzer stopped. Both together are worth ~9 GB
here, which is what decides whether the memory-aborted models fit.

**4. Start a transcript for the retry**, kept separate from the sweep's so each run has its
own record.

```powershell
Start-Transcript -Path C:/Users/dougd/rumoca-runs/fid-retry.log
```

**5. Run the retry.**

```powershell
cd C:/Users/dougd/source/repos/rumoca/hrw
./scripts/measure-fidelity.ps1 -ModelsFile C:/tmp/all-models.txt -Out C:/tmp/fid-full.csv -Profile C:/tmp/fid-full-memory.csv -RetryVerdicts 'aborted:free-ram','aborted:timeout'
Stop-Transcript
```

It should print **`cleared N stale row(s) with verdict(s): …`**, then
**`N model(s) to process, M already done`**.

**Read the second line, not the first.** *(Corrected 2026-08-01 — this said to expect
`retrying N model(s)`, wording the script stopped using on 2026-08-01 precisely because it
undercounted, and then told you that its absence meant nothing matched. Following that
literally concludes the corpus is complete when it is not.)*

The `cleared` line counts **rows it deleted**, so it stays silent when models are pending by
*absence* — which is the normal state after an earlier retry pass already removed their rows.
**`N model(s) to process` counts both kinds and is the number that matters.** If *that* line
says `nothing to do`, the corpus really is complete.

**6. Promote and commit**, as in "Afterwards" below.

#### The `-File` array trap, which cost a wasted pass

`powershell -File script.ps1 -RetryVerdicts 'a','b'` passes **one string `"a,b"`**, not a
two-element array — only `-Command` binds arrays properly. On 2026-08-01 this silently made a
retry pass a no-op, and **passing the flag was worse than omitting it**, because the
one-element default `@('aborted:free-ram')` *would* have matched.

`scripts/measure-fidelity.ps1` now splits on commas before reading the value, so it behaves
identically however it is invoked. The trap is recorded because it applies to **any** array
parameter passed through `-File`, not just this one.

#### What each verdict means for a retry

| Verdict | Retried by default? | Why |
|---|---|---|
| `aborted:free-ram` | **yes** | a fact about the machine at that moment, not the model |
| `aborted:timeout` | only on request | partly environmental — 529 s isolated against 901 s under load — but retrying by default would burn the full timeout on an unfinishable model every run |
| `aborted:proc-ceiling` | **never** | a model wanting more than the ceiling wants it regardless of what else is running |

### What the verdicts mean

| Verdict | Means | Do |
|---|---|---|
| `ok` | completed | nothing |
| `aborted:free-ram` | **the machine was tight**, not the model | retried automatically on the next run; close things or stop rust-analyzer |
| `aborted:proc-ceiling` | the model wants more memory than this machine can safely give | **a stated bound, not a defect** — see below. Never retried. |
| `aborted:timeout` | **HRW's compile path** is slow on that model — measured, not the checks | expected on very large systems; see *Where the cost on large systems actually is*, below |

#### Some models cannot pass on this machine, and that is a stated bound

Measured 2026-08-01. The Spice3 family was observed above **11.4 GB and still climbing** when
the watchdog stopped it. With Chrome and rust-analyzer both closed the machine offers **12.9
GB free**, and the 3 GB floor that keeps the desktop responsive leaves a practical ceiling of
**~9.9 GB** — *less than the 10 GB already configured*.

So the headroom is exhausted: **the models want more than the hardware can safely provide.**
That is a limit of the machine, not a defect in HRW or Rumoca, and the promote step writes it
into the report's sidecar as `not_checked` so the bound travels with the data rather than
beside it.

It is also mildly unsafe to keep attempting them: at ~0.7 GB/s growth those runs briefly left
~1.2 GB free, which is the territory that hung the machine on 2026-07-31. `proc-ceiling` is
never retried, so this does not recur.

The guards are `-MinFreeGB 3`, `-MaxProcGB 10` and `-TimeoutSec 900`, sampled every **500 ms**
**during** the run — 500 ms rather than 2 s because `ONEBIT` grew 1.4 GB inside a single
2 s interval. **The last two were calibrated on 2026-07-31 rather than guessed**: the
original 5 GB / 300 s were set before anything was measured, and both were marginally too
tight — the worst timeout model needs 529 s and 5,416 MB, missing the old ceiling by 300 MB,
and passes cleanly with zero violations once given room. **Stop rust-analyzer first**, or 10
GB will not be available.
Guard on **free RAM, not process size**: "the machine stays usable" is a free-RAM property,
and a ceiling above what the machine has free can never fire.

---

## The oracle run — System Modeler's verdict, and Claude runs it himself

```bash
ls hrw/test-models/*.mo > /tmp/test-models.txt
"/c/Program Files/Wolfram Research/WolframScript/wolframscript" \
  -script hrw/scripts/oracle.wls \
  -models /tmp/test-models.txt \
  -out "$TEMP/oracle-test-models.csv" \
  -kinds hrw/docs/reports/test-model-fidelity-report.csv \
  -timeout 90
```

**~3–7 s per test model**, so the whole set in a couple of minutes. Nothing about this run is long;
it is here because it belongs beside the other two in the chain, not because it costs anything.

*(This read "28 test models in about 110 seconds" until 2026-11-06, when there were 29. A per-item
cost does not rot; a total computed from a corpus size does, and the corpus grows whenever a
question needs a new test model.)*

### `-script`, not `-file` or `-args`

`wolframscript -file … -models x` fails with **`Parsing of options failed`**: `wolframscript`
claims the flags for itself, and `-args` is documented for `-api`/`-function` rather than scripts.
`-script <file> <args…>` is the form that populates `$ScriptCommandLine`. Three invocations were
lost to this; it is the first thing to check if the script seems to ignore its arguments.

### Do NOT drive it through the Wolfram MCP server

The recipe in `ideas.md` #43 is written for MCP tool calls, and that is fine for **one**
adjudication. For a sweep it is the wrong instrument, measured on 2026-11-06:

- The MCP tool aborts a call after **30 minutes of silence**, and a sweep prints nothing until it
  returns. Three calls were lost that way — **90 minutes**.
- An aborted call **discards everything the kernel computed.** Four results survived only because
  System Modeler leaves `.mat` files in `%LOCALAPPDATA%\Temp\WolframSystemModeler-15.0\WL`, which is
  evidence by accident, not a procedure.
- The server stayed wedged afterwards while the kernel sat **idle** — so even a one-line probe
  timed out. `wolframscript` has no such coupling and is the same kernel.

**The diagnosis that wasted most of that time was wrong.** The batch failing was read as "~2 minutes
per model, so a 28-model sweep cannot fit in one call". The `.mat` timestamps say the first three
models took **3, 3 and 4 seconds**. The sweep had always fitted; the server was the problem. Measure
the per-model cost from an artifact before concluding anything about batch size.

### What it emits, and why the columns are not negotiable

`name,kind,outcome,message,t_end,secs`, with `name` the join key — `docs/reports.md` is the
authority and says retrofitting that key later would cost the join. `kind` is **joined** from
whichever report `-kinds` names, never recomputed: `survey::classify` is the one definition of that
column and a second one in Wolfram would be the duplicate-definition shape
`no_second_copy_of_the_msl_root_list` exists to forbid. With no `-kinds` the column is left empty
rather than guessed.

`outcome` is one of `simulated`, `refused`, `import-failed`, `timeout`, `no-class`, `wrong-model`.

### Two traps the script handles for you

**`Import[…, "MO"]` returns the LAST class in a file; HRW compiles the FIRST.** A multi-class file
therefore adjudicates the wrong model and reports success while doing it. The script names the model
explicitly and then checks `sim["ModelName"]`, emitting `wrong-model` if they disagree. The first
class is found textually, which approximates HRW's AST order — which is exactly why the ModelName
check is not optional.

**One row is written and flushed per model**, so an interrupted run loses at most the model in
flight, and re-running skips what is already in the report. This is the same resume discipline
`measure-fidelity.ps1` has, and it exists for the same reason.

## Staging — do not jump straight to the full run

Of the twelve violations F6–F9 produced on their first real run, **nine were the check's
fault, not HRW's.** Running thousands of models against unfixed checks yields a flood
dominated by the instrument's own bugs.

| Stage | Corpus | For |
|---|---|---|
| A | 10 curated test models (the `slow-tests` suite) | baseline |
| B | ~20 MSL, spread | shapes the test models lack |
| C | ~53 stratified by IR shape | the extremes, where bugs live |
| **D** | full corpus | the artifact |

**Fix what each stage finds before starting the next.** Stage C found the F8 materialisation
bug that stages A and B could not, because the triggering shape — 48 equations but 110
functions — existed in neither.

---

## Afterwards — promote the output, do not leave it lying around

**A finished sweep costs hours. Do not leave it in a working directory.**

```powershell
cd C:/Users/dougd/source/repos/rumoca/hrw
cargo run -p hrw --example promote_run -- --report C:/Users/dougd/rumoca-runs/fid-<stamp>.csv --profile C:/Users/dougd/rumoca-runs/fid-<stamp>-memory.csv
git add hrw/docs/reports/msl-fidelity-* ; git commit -m "hrw: MSL fidelity report"
```

**Name the run; do not use `--run-dir` on the runs folder.** `--run-dir <d>` reads
`<d>/fid-full.csv`, a name `overnight-sweep.ps1` does not write — it writes
`fid-<stamp>.csv` — so pointed at `rumoca-runs` it found an August `fid-full.csv` on
2026-11-07, and only the larger-report guard below stopped it promoting 2,614 stale rows.

`tools/promote_run.rs` **copies** (never moves) into `docs/reports/` as `msl-fidelity-report.csv` plus a
provenance sidecar, and **refuses to replace a larger report with a smaller one** unless
forced — the likeliest accident is promoting a partial re-run over a complete sweep.

**Three files, three different jobs — do not confuse them:**

| File | Scope | Committed? |
|---|---|---|
| `docs/reports/test-model-fidelity-report.csv` | 10 curated test models, written by the pre-commit **test** | yes, and it churns |
| `docs/reports/msl-fidelity-report.csv` | the **full MSL corpus** — the artifact | yes, deliberately |
| `C:/Users/dougd/rumoca-runs/*` | in-progress and historical run output | no — durable working area |

**Run output goes to `C:/Users/dougd/rumoca-runs/`, never `C:/tmp`.** Temp directories get
cleaned by Windows, and Claude generates scratch files there constantly. The original version
of this runbook said `C:/tmp`, which put hours of work one cleanup away from gone.

## Afterwards

- Restart rust-analyzer: `Ctrl+Shift+P` → **`rust-analyzer: Restart server`**.
- Commit the regenerated `docs/reports/msl-survey.csv` and its `.meta.json` together; the sidecar is
  what lets the table say which Rumoca and which MSL it describes.
- If a run was interrupted and resumed, the CSV is still sorted and deterministic — the
  merge sorts, and the fidelity report is written in corpus order.

## Why the checks look the way they do — the testing architecture

*(Moved here from `architecture.md` §11 on 2026-12-23, when that file became a map. The sections above are the how; this is the why.)*

**Five different questions, five instruments.** The clarifying frame is that these are not
layers of one suite — they answer *different* questions, and conflating them is how a
project acquires a false sense of coverage.

| Question | Instrument | Who can run it | Lives in |
|---|---|---|---|
| Does HRW's own code work? | the fast unit suite, `cargo test -p hrw --lib` | Claude | every `src/*.rs` |
| Does HRW work against a real compile? | the slow tests, `--features slow-tests` | Claude | `src/worker.rs`, `src/fidelity.rs` |
| Does the window show what HRW computed, where it should? | the window's tests (elements found by name and clicked) | Claude | `gpui/tests/window.rs` |
| **Does the rendered UI look right?** | a picture (`shot`), then Doug's eyes | Claude looks; **only Doug confirms** | `gpui/examples/shot.rs` |
| **Does HRW tell the truth about Rumoca?** | F1-F9 fidelity checks | Claude | `src/fidelity.rs`, `src/worker.rs` |
| **Does Rumoca tell the truth about Modelica?** | the oracle (System Modeler) | Doug's tools (Windows) | `scripts/oracle.wls`, `docs/reports/test-model-oracle-report.csv` |
| How much of Modelica does Rumoca handle? | the MSL survey | Claude | `tools/survey_msl.rs` |
| Do the docs still point at real code? | citation checker, provenance tags | Claude | `src/doc_citations.rs` |

Row 4 is the one to stare at. **Claude can look at a picture, and a picture can still be
wrong where a test is right**: a clipped child is still found by a test that looks elements up.
So the window's tests check what is drawn and where, `shot` lets Claude look before calling a
view ready, and where only the screen can show it, Doug's report is the verification. *(Until
2026-12-04 this row was the fixture labs, which HRW no longer shows; until 2026-12-11 the
window was egui's, tested with `egui_kittest`.)* The window's tests run in the gate on every
code change ([`running-things.md`](running-things.md), *Match the gate to the change*).

### When each runs

Policy in `docs/fidelity-plan.md`, summarised: the fast loop every edit; the pre-commit run
— which **includes the small-scale fidelity checks** — every commit; the large-scale suite
on three triggers: after a Rumoca rebase, before an upstream PR, and when HRW changes how it
emits or reads stage JSON. That third trigger is code-shaped rather than judgement-shaped on
purpose, because "when a change gives reason to doubt fidelity" is exactly the judgement
that has already failed twice.

### The design decisions that make it affordable

**Invariants, not expected answers.** The load-bearing decision. Over thousands of
unfamiliar models, *"is this the right answer for this model?"* is an investigation per row
— the triage cost that ruled out a compile census (`ideas.md` #51). An invariant asks
instead whether a property holds for *every* model, so a violation is definitionally a bug
with nothing to adjudicate. F4 — *the BLT blocks partition the equations* — needs no
knowledge of the model at all.

**Reading is safe; re-deriving is not.** HRW does two things with Rumoca's output:

| | Failure mode |
|---|---|
| Reads a phase result and renders it | **distortion** — a dropped field, a transposed index |
| **Re-runs the algorithm** to animate it | **divergence** — a *different answer*, presented as the compiler's |

`tearing_anim`, `matching_anim` and `tarjan_anim` all re-ran, when this was written.
**F1 existed entirely for that second row**, because an animation teaching a decision
Rumoca never made is the worst failure available to a tool whose purpose is explanation.
*(All three now play frames captured from the compile, or a live session through it, and
F1 was retired into `check_f2`. Past tense since the 2026-11-07 sweep.)*

**Non-vacuity guards.** Every check skips subjects it does not apply to, so a corpus
producing no blocks and no matchings would pass in silence. Hence the floors ("at least 5
reports had a matching") and the printed coverage line: **"0 violations" means nothing
without "over how much".**

**The checkers are themselves tested.** Each of F2-F5 is handed a report that violates it
alone (`fidelity::tests::each_invariant_catches_its_own_violation`). A clean run is then
evidence rather than an absence of evidence.

**Attribution discipline.** `tools/survey_msl.rs` calls `Session` directly rather than
going through `WorkerState::compile`. Routed through HRW, a bug in HRW's stage extraction
would be recorded as a *Rumoca* failure — the misattribution that turns a capability map
into an unfair scorecard (`docs/upstream-strategy.md`).

**The reports compose.** `docs/reports.md` is the authority: an oracle mismatch is an
admissible upstream finding **only if that model is also fidelity-green**, since otherwise
the mismatch may be HRW lying rather than Rumoca erring. **Survey → eligible; fidelity →
trustworthy; oracle → findings.** All three reports share their first four columns and are
joined on `name`, read by the single loader in `src/report.rs`.

### The survey, and why it looks the way it does

`tools/survey_msl.rs` compiles every MSL model and records outcome plus IR shape. Its
shape was decided by measurement rather than design taste:

- **Reduction is capped** (`--max-reduce-eq`, default 800). A full run reached model 1,400
  of 2,626 in 29 minutes, then spent **97 more on four models** — the Spice3 four-bit-adder
  family, 2,477 to 10,175 equations. The median model needing reduction has **24**
  equations, so the cap skips 5.9% of reductions and removes ~93% of the cost. Skipped rows
  are recorded, never omitted: **a stated bound is honest; an unfinishable run is not.**
- **Sharded by process** (`--slice i/N`). `Session` is not thread-safe, and separate
  processes make the question moot: each has its own session, one shard crashing does not
  take the run, and memory is observable per worker. Slicing indexes the sorted name list
  and `--merge` sorts, so output is byte-identical whatever the shard count — which is what
  keeps it reproducible for a maintainer.
- **Sessions are rebuilt periodically** (`--rebuild-every`). One session accumulated 8.3 GB
  of committed memory over 2,626 compiles. Rebuilding bounds that, and is what lets several
  shards fit in RAM at once. It also bounds exposure to `upstream-issues.md` #1, where a
  failed resolve can poison a later compile in the same session.
- **Written incrementally, and instrumented.** Rows are appended and flushed as produced, so
  a run is resumable and watchable — the first full run wrote nothing until the end and was
  piped through `tail`, which buffers to EOF, so a kill at 96% would have discarded
  everything with no progress ever shown. A health line every window now reports rate,
  outcome mix and the slowest model; any model over `--slow-secs` is named immediately with
  its equation count. **Anomalies are judged against the run's own history** — a window over
  3× its median so far, or a success rate collapsing to half the run's average — rather than
  against thresholds someone guessed.

### Running the checks at scale — two callers, one definition

The F1-F9 checks have **two callers**, and that is deliberate:

| Caller | Corpus | Role |
|---|---|---|
| `fidelity::tests` | the 10 curated test models | fast pre-commit gate |
| `tools/fidelity_msl.rs` | any named subset of the MSL survey | the scale runs |

The checks themselves are ordinary module functions in `src/fidelity.rs`, not test-only code.
They were test-only until 2026-07-31; moving them out was necessary for the second caller and
is *right* for a reason beyond that — **a check that exists twice is a check that drifts**,
which is the exact defect F1 and F7 each found in HRW itself.

### Bounded by process lifetime, and why that is not paranoia

**An unbounded 53-model run made the development machine unusable and forced a hard
power-cycle** (2026-07-31). The runner rebuilt its session every 200 models; the corpus was
53, so **no rebuild ever fired**, and one session accumulated across the largest systems in
the MSL — a 10,175-equation model and one with 110 functions whose inlined bodies are
enormous.

**The lesson is not "rebuild more often".** It is:

> A session rebuild releases what the *session* holds. It cannot release what the allocator
> has fragmented or what any other cache retains. **Only process exit is a memory bound**,
> because the OS reclaims unconditionally.

So the runner processes `--max-models` (default 25) and **exits**; `--resume` skips rows
already in the report and the sink appends. `scripts/measure-fidelity.ps1` runs ONE MODEL PER
PROCESS with a watchdog and
**refuses to start one below a free-RAM floor**, so the failure mode is *"stops early and says
so"* rather than *"takes the desktop down"*. Verified by watching free RAM return to the same
value after every chunk.

**Never run this unbounded.** The cost of being wrong is not a slow run; it is someone's
machine.

**And chunking alone is NOT sufficient — measured, not assumed.** The first chunked re-run
took free RAM from 13 GB to 6.5 GB in a single 10-model chunk, and the next chunk reached
4.28 GB resident with 3.5 GB free before it was killed. Two things were wrong:

- **A single chunk is unbounded.** Chunking bounds accumulation *across* chunks; it does
  nothing about ten expensive models inside one.
- **The free-RAM floor checks at the wrong moment.** It runs *between* chunks, so it can
  never stop a chunk already in flight — which is the only moment that matters.

The per-model footprint is the real quantity, and it is not yet measured. Until it is,
**chunk size must be small enough that one chunk cannot exhaust RAM**, and the honest
statement is that this harness has a known, unquantified memory cost per model — not that it
is safe.

There is a second lesson worth keeping, because it is about process rather than memory: the
survey had already taught all of this that same morning — `--slice`, `--resume`,
`--rebuild-every` and incremental writes were built for exactly this failure — and none of it
was carried across to a runner that does *more* per model. **A lesson learned in one tool is
not learned until it is applied to the next one.**

### Staged corpora — small first, deliberately

Nine of twelve violations in F6-F9's first runs were the *check's* fault. Running the full
corpus first would produce a flood dominated by the instrument's own bugs, and triaging that
is miserable. So the corpus grows in stages, each one's failures fixed before the next:

| Stage | Corpus | What it is for |
|---|---|---|
| **A** | 10 curated test models | the baseline; already green |
| **B** | ~20 MSL, spread | shakes out *"my check assumes a shape MSL does not have"* |
| **C** | ~50, **stratified by IR shape** | the extremes, where the bugs are; measures real cost |
| **D** | the full sample | the run that produces the artifact |

**Stage C is not cheaper per model than a random sample — it is more expensive**, because
stratification deliberately selects the tails. That is the point of it: stage C found the F8
materialisation bug precisely because it selected a model with 110 functions, a shape neither
the curated test models nor a 20-model spread contained.

A stratified selection must be checked for *empty strata*. The first stage-C selection
returned 37 models with **zero failures** in it, because failure rows carry no `n_equations`
and a "skip zero-valued" guard silently dropped every failure bucket — leaving F9 with no data
at all. A stratum that quietly vanishes looks exactly like one that was covered.

### Running the checks at scale without taking the machine down

**On 2026-07-31 an unbounded fidelity run made Doug's machine unusable and forced a hard
power-cycle.** Everything in this subsection exists because of that, and it is written out
in full because the reasoning is less obvious than the fix.

#### What went wrong

The runner rebuilt its `Session` every 200 models. The corpus was **53**, so **no rebuild
ever fired**, and one process accumulated across the largest systems in the MSL — a
10,175-equation model, and one with 110 functions whose inlined bodies are enormous.

**The mistake was believing a session rebuild is a memory bound. It is not one.** A rebuild
releases what the *session* holds; it cannot release what the allocator has fragmented or
what any other cache retains. **Only process exit does**, because the OS reclaims
unconditionally.

Worse, the lesson was already available: the survey had run away that same morning, and
`--slice`, `--rebuild-every`, `--resume` and incremental writes were built precisely so a
long run could not. None of it was carried to the fidelity runner, which does strictly *more*
per model.

#### The design that replaced it

**One model per process.** `scripts/measure-fidelity.ps1` launches `fidelity_msl --max-models 1
--resume` per model, so the worst case is bounded by a single model rather than by a corpus.
Measured peaks: **0.9-3.2 GB per model**, which explains the 6.5 GB a ten-model chunk
reached.

**Guard on FREE RAM, not on process size.** "The machine stays usable" is a free-RAM
property. A 10 GB process is fine with 20 GB free; a 6 GB process is fatal with 1 GB free.
Doug proposed a 30 GB ceiling; the machine has **31.7 GB total and had 7.8 GB free**, so that
guard could never have fired — and *a guard that cannot trigger is indistinguishable from no
guard*, which is precisely how the first crash happened.

| Guard | Value | Why |
|---|---|---|
| free-RAM floor | 3 GB | below this Windows thrashes and the desktop stops responding |
| process ceiling | 5 GB | secondary net, ~2x the worst model observed |
| sample interval | **2s, during the run** | a between-chunks check cannot stop a chunk in flight |

**An abort is a measurement, not a failure** — "this model needs more than the ceiling" is a
fact worth recording, and it lands in the profile as a verdict.

#### But two aborts are not the same kind of fact

`aborted:proc-ceiling` and `aborted:timeout` are properties of the **model**. `aborted:free-ram`
is a property of the **machine at that moment** — three models aborted that way while
rust-analyzer held 5.7 GB, and had ample room minutes later.

So the profile **retries free-RAM aborts and keeps the others**. Treating a transient machine
state as a settled result would bake it into the artifact permanently, and it would do so on
exactly the heavy models a stratified corpus exists to exercise.

#### The IDE is a bigger consumer than the harness

Measured, and counter-intuitive enough to record: **rust-analyzer alone held more resident
memory than two parallel fidelity workers would need** — 5.7 GB while indexing.

Why this workspace is close to a worst case for it: **173k lines of our code against 989
dependency packages and 642 MB of third-party source**, a ratio near 100:1. `wgpu`, `naga`,
`ash`, `nalgebra` and `faer` are all expensive to index — a shader compiler, four GPU backends,
and deeply generic numerics. rust-analyzer's cost tracks the **dependency closure**, not the
project's line count, so a much larger project with lighter dependencies would index faster.

**Do not kill the process to reclaim it.** VS Code treats an unexpected exit as a *crash* and
restarts the server within seconds; the only effect is paying the re-index cost again. A kill
was measured to be undone in under two minutes. The durable stop is Command Palette →
**"rust-analyzer: Stop server"**, an *intentional* stop the client does not resurrect —
verified 2026-07-31, and it freed **5.5 GB** (4.55 -> 10.06 GB free).

That is a VS Code command and unreachable from a shell, so `scripts/measure-fidelity.ps1` **reports
rather than acts**: a pre-flight naming the exact command when headroom is thin, and a
closing reminder to restart. Automating the reminder is possible; automating the action is
not, and attempting it would make things worse.

#### Where the cost on large systems actually is — measured, after a wrong first answer

**Measured 2026-07-31** by running one model with each check individually enabled
(`--only-checks`), which turns the per-process watchdog into a per-check profiler. Subject:
`Modelica.Electrical.QuasiStatic.Machines.Examples.TransformerTestbench`, 4,193 equations.

| checks enabled | peak RSS | seconds |
|---|---|---|
| **none** | **3,541 MB** | **30.2** |
| F2 | 3,525 MB | 32.6 |
| F3, F4, F5, F6, F7 | ~3,500 MB each | ~30.7 each |
| all | 3,525 MB | 43.0 |

**With no checks running at all: 30.2 s and 3.5 GB.** Memory is flat across every row — the
checks contribute essentially nothing to it — and the checks add ~13 s on top of a 30 s
baseline, about 42%.

**So the cost is in HRW's own compile path, not in F1-F9.** The earlier note in this section
claimed the opposite, and stated it as fact: it inferred from the survey taking 18.4 s on
`IMC_Transformer` while the fidelity sweep exceeded 300 s that the difference must be the
checks. It is not. **The two runs do not use the same compile path.**

| | Calls | Builds |
|---|---|---|
| survey | `Session::compile_model_strict_reachable_uncached_with_recovery` | the `CompilationResult` |
| fidelity sweep | `WorkerState::compile_model_by_name` | **that, plus ten stage JSON trees, `def_index`, the equation sheet, the identifier index, and three sets of animation frames** |

That extra construction is what costs 30 s and 3.5 GB, and it is what blows past 5 GB on the
Spice3 models (10,175 equations, 7.7 GB) in **under twenty seconds** — fast and enormous,
which is the signature of allocation rather than computation.

**This matters for what to fix.** Optimising the checks would recover ~42%, on a baseline
that is already over the timeout for the largest models. The scaling problem is in **stage IR
construction**, which is HRW's own product and used by the app itself — so it is a finding
about HRW's behaviour on large models, not about the test harness.

*Inference — not checked against the source.* Within that path the likely dominators are the
ten `serde_json::Value` stage trees, which materialise the entire IR as an owned tree per
stage. `docs/ideas.md` #54 Part B — per-phase timing — would settle it.

**Recorded at length because the wrong answer survived two rounds of reasoning.** The first
explanation blamed a deadlocked `OutputCapture`; the second blamed the checks and was written
into this document; only running the model with the checks *switched off* settled it. A cost
hypothesis is cheap to state, expensive to trust, and worth measuring before it is documented.

#### Whether to buy more RAM

Checked rather than assumed, because it looked like an obvious yes. **It is not.** DDR5 64 GB
kits were ~$870-970 in July 2026 — DRAM makers shifted capacity to HBM for AI accelerators,
and prices are expected to stay elevated until ~2028.

More importantly, **RAM was never the problem**: the crash was an unbounded run, and the work
is now bounded and safe at 32 GB. More memory would buy only wall-clock — six parallel
workers at ~2.5 GB each, turning a ~45-minute serial sweep into ~8 minutes. **Not worth $800
for a run performed a few times a month.** Stopping the language server during a sweep buys
more headroom than half that upgrade would.

### What has actually gone wrong — the instructive part

**Of 12 violations across F6-F9's first runs, nine were the check's fault**, and they share
one shape:

> **A check that knows one form of the truth reports every other form as a defect.**

F6 re-listed the DAE's variable partitions by hand, omitted the two discrete ones, and
reported `BouncingBall`'s `c` as a phantom variable. F9 demanded structure from stages where
Rumoca supplied none — carrying nothing is *faithful* there — and then looked for it under
`"error"` when `OverInitRc` publishes a determinacy verdict and no error key at all. That is
the same failure mode as HRW inventing a decision, one level up: on the instrument rather
than the subject.

The three **real** bugs, by contrast:

| Check | Bug |
|---|---|
| F1 | the singular matching resolved **0 of 97** equations on `Drivetrain` — `partial_matching_to_json` reimplemented `equation_label` and drifted from it |
| F7 | **6,169 broken node paths** — object keys containing `.` were written bare, split into segments on the way back, and navigated to nothing |
| F5 | would have caught F1's bug independently, from a different direction |

All three were **HRW-internal drift**: weeks old, introduced by ordinary work, and none
suspected by anyone. That is why the small-scale checks sit in the pre-commit run rather
than behind a trigger.

**And one the whole suite could not see:** F1-F9 were green while `cargo build -p hrw --bin
hrw` was broken, because `cargo test` never builds the binary. A green suite describes only
what it covers.

### The honest limit

**F1-F9 establish that HRW agrees with Rumoca. They do not establish that Rumoca is right,
and they do not test the rendered UI.** Every published document must carry that
qualification, for the reason `docs/upstream-strategy.md` gives: one visible overreach costs
more than several missing checks.
