"""Linux-only native core benchmark. No editor or real profile access."""
import hashlib, json, os, pathlib, platform, subprocess, sys, tempfile, time

binary=pathlib.Path(sys.argv[1]).resolve()
if sys.platform!="linux":
    raise SystemExit("Linux /proc required")
with tempfile.TemporaryDirectory() as folder:
    fixture=pathlib.Path(folder)/"catalog.json"
    fixture.write_text(json.dumps(dict(schemaVersion=4,entitlements=[
        dict(id=f"id{i}",verseKey=f"Key{i}",name=f"Offer {i}") for i in range(1,101)],bundles=[])))
    samples=[]
    for _ in range(21):
        start=time.perf_counter_ns()
        output=subprocess.check_output([binary,"inspect",fixture],timeout=10)
        samples.append((time.perf_counter_ns()-start)/1e6)
        assert json.loads(output)["records"]==100
    with subprocess.Popen([binary,"mcp",fixture],stdin=subprocess.PIPE,stdout=subprocess.PIPE) as p:
        p.stdin.write(b'{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"utm_inspect"}}\n')
        p.stdin.flush()
        assert not json.loads(p.stdout.readline())["result"]["isError"]
        proc=pathlib.Path("/proc")/str(p.pid)
        def cpu():
            fields=(proc/"stat").read_text().rsplit(")",1)[1].split()
            return int(fields[11])+int(fields[12])
        rss=int((proc/"statm").read_text().split()[1])*os.sysconf("SC_PAGE_SIZE")
        start=cpu()
        time.sleep(2)
        idle=(cpu()-start)*1000/os.sysconf("SC_CLK_TCK")
        p.stdin.close()
        assert p.wait(timeout=5)==0
    warm=sorted(samples[1:])
    print(json.dumps(dict(platform=platform.platform(),sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
        binaryBytes=binary.stat().st_size,firstLaunchMs=samples[0],p50Ms=warm[9],p95Ms=warm[18],
        workingSetBytes=rss,idleCpuMs=idle),indent=2))
