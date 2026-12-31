# Check a price change with the CLI

Try the same Expedition Pass with two starting inventories. Save three baseline checks, preview a price of 700 and rerun the original checks. Everything uses fictional catalog data on this computer.

## Try it in a fresh folder

Open a terminal **in the extracted folder containing this guide and the CLI**. On Linux that’s the `native` folder. Run one complete block below. It copies only the six example inputs into a new temporary folder and leaves the original download untouched. The last line shows where to inspect the JSON results. Keep that folder if you want to edit the examples.

### Windows · PowerShell

```powershell
& {
    $ErrorActionPreference = 'Stop'
    $PSNativeCommandUseErrorActionPreference = $false
    $utm = (Get-Item -LiteralPath .\utm.exe).FullName
    $guide = Get-Content -LiteralPath .\EXAMPLE.md -Raw -Encoding UTF8
    $work = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ('utm-pass-' + [guid]::NewGuid()))
    foreach ($name in '{{NAMES}}'.Split(' ')) {
        $match = [regex]::Match($guide, '(?ms)^### ' + [regex]::Escape($name) + '\r?\n\r?\n\x60{3}json\r?\n(.*?)\r?\n\x60{3}\r?$')
        if (!$match.Success) { throw "Missing $name" }
        [IO.File]::WriteAllText((Join-Path $work.FullName $name), $match.Groups[1].Value + [char]10)
    }
    function Invoke-StoreCheck($file, $command, $expected = 0) {
        $arguments = $command.Split(' ')
        $raw = & $utm @arguments
        if ($LASTEXITCODE -ne $expected) { throw "Check failed for $file" }
        [IO.File]::WriteAllText((Join-Path $work.FullName $file), ($raw -join [char]10))
        $raw | ConvertFrom-Json
    }
    $previousEncoding = [Console]::OutputEncoding
    Push-Location -LiteralPath $work.FullName
    try {
        [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
{{WINDOWS}}
        "New player spent $($buyer.simulatedVBucks) and received $($buyer.granted) pass."
        "Owner spent $($owned.simulatedVBucks) and received $($owned.granted) more. Reason = $($owned.reasons[0])."
        "Before = $($first.matched) matches. Proposed edit = $($change.changed) changes. Original = $($replay.matched) matches."
        $work.FullName
    } finally {
        [Console]::OutputEncoding = $previousEncoding
        Pop-Location
    }
}
```

### Linux · shell with Python 3

```sh
python3 -I -B - <<'PY'
import json, re, subprocess, tempfile
from pathlib import Path
utm = Path('utm').resolve(strict=True)
guide = Path('EXAMPLE.md').read_text(encoding='utf8')
work = Path(tempfile.mkdtemp(prefix='utm-pass-'))
for name in '{{NAMES}}'.split():
    match = re.search(r'^### '+re.escape(name)+r'\n\n\x60{3}json\n(.*?)\n\x60{3}$', guide, re.M | re.S)
    if not match:
        raise SystemExit('Missing '+name)
    (work/name).write_bytes((match[1]+'\n').encode())

def run(file, command, expected=0):
    result = subprocess.run([utm, *command.split()], cwd=work, stdout=subprocess.PIPE)
    if result.returncode != expected:
        raise SystemExit('Check failed for '+file)
    (work/file).write_bytes(result.stdout)
    return json.loads(result.stdout)

{{LINUX}}
print('New player spent', buyer['simulatedVBucks'], 'and received', buyer['granted'], 'pass.')
print('Owner spent', owned['simulatedVBucks'], 'and received', owned['granted'], 'more. Reason =', owned['reasons'][0]+'.')
print('Before =', first['matched'], 'matches. Proposed edit =', change['changed'], 'changes. Original =', replay['matched'], 'matches.')
print(work)
PY
```

## What to look for

- The new player receives one pass and spends 750 simulated V-Bucks. The owner receives zero, keeps one pass and spends zero. A blocked attempt never reaches the purchase prompt.
- The first baseline replay returns three matches. The proposal returns status **1** with **two changes**. The canceled prompt has a different listing price. The successful purchase changes both the price and simulated spend. The Prism Shards concurrent request still matches.
- The final replay returns status **0** and three matches. The proposal only previews an edit. If you see a different result, check the inputs and the active catalog before accepting a new baseline.

Open `proposal.json` to inspect each changed field. To explore a wider change, use `preview-plus-50.json` instead of `pass-700.json` in the same preview command. The last replay checks the unchanged catalog.

You can also save the JSON blocks manually as UTF-8 and run the `lab` commands directly with your copy of `utm`. Save the output of `record_matrix` as `checks.json`. A client using [stdio](CONTRACT.md) can call `utm_lab` with `simulate`, `record_matrix` and `check` on the same input. Copy the recorded `suite` into each check. Supply the array from `pass-700.json` as `operations` only for the proposed change.

## Example files

{{FILES}}
