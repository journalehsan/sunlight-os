# PRISM-02-M3A installed qualification

1. Check dev.sh status and version. Boot installed generation 63 headless.
   Capture KV startup, shutdown request, descriptions, references, lease
   settlement and reply from vm/dev/serial.log. Stop on refused sync.
   Never force exit, repair or replace State to qualify this gate.
2. After clean settlement and a verified fix, check dev.sh apps, then
   dev.sh update terminal, version terminal. Use a full update --headless
   for system changes. Open Terminal anew and verify terminal plus base
   version, installation UUID and hashes.
3. In a fresh Windows tab run the following lines. Expect ascending a,b,
   a count of two and sum of three, then False, one error and exit 42.
   Check the tab exit status. Preserve the tree.

       New-Item m3a -ItemType Directory
       Set-Content m3a/b bb -NoNewline
       Set-Content m3a/a a -NoNewline
       ls m3a | Where-Object Length -gt 0 | Sort-Object Name | Select-Object -First 2 | ForEach-Object -Process Name
       ls m3a | Measure-Object -Property Length
       Get-Item m3a/missing -ErrorAction SilentlyContinue
       $?
       $Error.Count
       exit 42

4. Run dev.sh reboot and require both leases synchronized and released,
   successful settlement and a cold installed boot with no repair. Check
   dev.sh verify, version terminal and verify terminal after reopening.
5. In a new Windows tab repeat the listing pipeline and measurement.
   Check cat m3a/a and cat m3a/b for a and bb, $? for True, $Error.Count
   for zero and exit 7 for tab status 7. Record each step separately.
