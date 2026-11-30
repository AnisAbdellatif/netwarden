#!/bin/bash
# Linux acceptance test for blocking, speed limits, UDP counting and the lease; exits non-zero
# if a check fails. Without real root (user + network namespace root; needs unprivileged user
# namespaces): cargo build -p netcli && unshare -Urn --fork bash scripts/linux-e2e.sh
# As root (CI): sudo unshare -n --fork bash scripts/linux-e2e.sh
# Needs curl, python3, nsenter, bc, nft, tc.
# ns A = this shell (runs netwarden-cli run); ns B = "the internet" over a veth.
REPO=$(cd "$(dirname "$0")/.." && pwd)
CLI="$REPO/target/debug/netwarden-cli"
# Plain root: under sudo, NetWarden would write the (root-owned) config dir as $SUDO_UID.
unset SUDO_UID PKEXEC_UID
D=$(mktemp -d); export NETWARDEN_CONFIG_DIR=$D
W=$(mktemp -d); mkdir -p $W/srv
PY=$(readlink -f "$(command -v python3)")
head -c 60000000 /dev/zero > $W/srv/big

ip link set lo up
unshare -n sleep infinity & BPID=$!
sleep 0.3
ip link add v0 type veth peer name v1
ip link set v1 netns $BPID
ip addr add 10.9.0.1/24 dev v0; ip link set v0 up
ip route add default via 10.9.0.2 dev v0
inb() { nsenter -t $BPID -n "$@"; }
inb sh -c 'ip link set lo up; ip addr add 10.9.0.2/24 dev v1; ip link set v1 up'
inb python3 -m http.server 8000 --bind 10.9.0.2 -d $W/srv >/dev/null 2>&1 &
# Upload sink: prints bytes/s of each connection.
inb python3 -c '
import socket,time
s=socket.socket(); s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1); s.bind(("10.9.0.2",9000)); s.listen()
while True:
    c,_=s.accept(); n=0; t=time.time(); last=t
    while (b:=c.recv(65536)):
        n+=len(b)
        if time.time()-last>=1: last=time.time(); print(f"UPLOAD {n/(last-t):.0f} B/s (avg so far)", flush=True)
    c.close()
' > $W/sink.log 2>&1 &
sleep 0.5

down() { curl -s -o /dev/null --max-time ${1:-5} -w '%{speed_download}' http://10.9.0.2:8000/big; }
up() { timeout ${1:-5} python3 -c 'import socket;s=socket.create_connection(("10.9.0.2",9000));b=bytes(65536)
while True: s.sendall(b)' 2>/dev/null; grep avg $W/sink.log | tail -1; }
say() { echo "== $*"; }
FAIL=0
# check NAME VALUE MIN MAX: integer VALUE within [MIN, MAX].
check() { if [ "${2:-x}" -ge "$3" ] 2>/dev/null && [ "$2" -le "$4" ]; then echo "  ok: $1 ($2)"; else echo "  FAIL: $1 (got ${2:-nothing}, want $3..$4)"; FAIL=$((FAIL+1)); fi; }

say "baseline down $(down 2) B/s"
$CLI run > $W/run.log 2>&1 & RUN=$!
sleep 1.5
$CLI status

say "limit curl down 500KB/s (=512000 B/s)"
$CLI rules add limit /usr/bin/curl down 500KB >/dev/null; sleep 1.5
R=$(down 6); say "down $R B/s"; check "500KB/s down limit" "${R%.*}" 450000 580000
nft list table inet netwarden >/dev/null && echo "nft table present"
tc -s class show dev nw-in | head -3

say "limit python3 up 200KB/s (=204800 B/s)"
$CLI rules add limit $PY up 200KB >/dev/null; sleep 1.5
U=$(up 6); say "$U"; check "200KB/s up limit" "$(echo "$U" | grep -o '[0-9]*' | head -1)" 180000 240000

$CLI rules clear $PY >/dev/null
say "python3 (no rule) down unaffected"
python3 -c 'import urllib.request,time;t=time.time();n=len(urllib.request.urlopen("http://10.9.0.2:8000/big").read(20000000));print(f"python {n/(time.time()-t):.0f} B/s")'

say "open connection gets a new limit: start unlimited, then 300KB/s"
$CLI rules clear /usr/bin/curl >/dev/null; sleep 1.5
curl -s -o /dev/null --limit-rate 5M --max-time 9 -w 'whole-transfer avg %{speed_download} B/s\n' http://10.9.0.2:8000/big & C=$!
sleep 2; $CLI --json monitor --count 1 --app curl | grep -o '"down":[0-9]*' | sed 's/^/before: /'
$CLI rules add limit /usr/bin/curl down 300KB >/dev/null; sleep 3
A=$($CLI --json monitor --count 2 --app curl | grep -o '"down":[0-9]*' | tail -1 | cut -d: -f2)
# The meter still falls from ~2.5 MB/s 3 s after the limit; under the limit means throttled.
check "limit on an open connection" "$A" 50000 400000
wait $C
$CLI rules clear /usr/bin/curl >/dev/null

say "block curl out"
$CLI rules add block /usr/bin/curl out >/dev/null; sleep 1.5
S=$(date +%s.%N); curl -s -o /dev/null --max-time 5 http://10.9.0.2:8000/; E=$?; echo "curl exit $E after $(echo "$(date +%s.%N) - $S" | bc | cut -c1-4)s"
check "blocked curl refused (exit 7)" $E 7 7
python3 -c 'import urllib.request;print("python still gets", len(urllib.request.urlopen("http://10.9.0.2:8000/").read()), "bytes")'
$CLI rules clear /usr/bin/curl >/dev/null

say "block python3 in"
python3 -c '
import socket
s=socket.socket(); s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1); s.bind(("10.9.0.1",8001)); s.listen()
while True:
    c,_=s.accept(); c.recv(1024); c.sendall(b"HTTP/1.0 200 OK\r\n\r\nok"); c.close()
' & SRV=$!
sleep 1.5; ss -ltn | grep -c 8001 | sed "s/^/listening: /"
echo "before: $(inb curl -s -o /dev/null --max-time 3 -w '%{http_code}' http://10.9.0.1:8001/)"
$CLI rules add block $PY in >/dev/null; sleep 1.5
inb curl -s -o /dev/null --max-time 3 http://10.9.0.1:8001/; check "incoming blocked (exit 7)" $? 7 7
echo "python out still works: $(python3 -c 'import urllib.request;print(urllib.request.urlopen("http://10.9.0.2:8000/").status)')"
$CLI rules clear >/dev/null; sleep 1.5
check "incoming unblocked (HTTP 200)" "$(inb curl -s -o /dev/null --max-time 3 -w '%{http_code}' http://10.9.0.1:8001/)" 200 200
kill $SRV

say "UDP counted per app: python3 sends ~500 KB/s, the peer answers ~1000 KB/s"
inb python3 -c '
import socket
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.bind(("10.9.0.2",9001))
while True:
    b,a=s.recvfrom(2048); s.sendto(b,a); s.sendto(b,a)
' & USRV=$!
timeout 13 python3 -c '
import socket,time
s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM); s.connect(("10.9.0.2",9001)); s.setblocking(False); b=bytes(1000)
while True:
    for _ in range(50): s.send(b)
    try:
        while s.recv(2048): pass
    except BlockingIOError: pass
    time.sleep(0.1)
' & sleep 12
L=$(grep " $PY\$" $W/run.log | tail -1); echo "$L"  # by path: the name may be the menu entry's
# Down column in KB/s (the CLI prints KB/s at these rates).
check "UDP down counted for python3 (KB/s)" "$(echo "$L" | grep -oE '[0-9.]+ KB/s' | head -1 | cut -d. -f1 | cut -d' ' -f1)" 700 1300
kill $USRV

say "shutdown cleans up"
$CLI rules add limit /usr/bin/curl down 1MB >/dev/null; sleep 1.5
check "ifb devices while limiting" "$(ip -br link | grep -c nw-)" 2 2
kill -INT $RUN; wait $RUN
check "nft tables after exit" "$(nft list tables | grep -c netwarden)" 0 0
check "ifb devices after exit" "$(ip -br link | grep -c nw-)" 0 0
check "redirect filters on v0 after exit" "$(tc filter show dev v0 ingress | grep -c .)" 0 0
say "lease: rules lapse 30 s after the last heartbeat"
$CLI rules clear >/dev/null; $CLI rules add block /usr/bin/curl out >/dev/null
$CLI run >> $W/run.log 2>&1 & RUN=$!
sleep 36; curl -s -o /dev/null --max-time 3 http://10.9.0.2:8000/; check "36 s running, heartbeats renew: blocked (7)" $? 7 7
kill -STOP $RUN  # hung: holds the queue, no verdicts, no heartbeats
curl -s -o /dev/null --max-time 3 http://10.9.0.2:8000/; check "hung: stalled in the queue (28)" $? 28 28
sleep 31; curl -s -o /dev/null --max-time 3 http://10.9.0.2:8000/; check "hung 31 s+: rules lapsed (0)" $? 0 0
kill -CONT $RUN; sleep 7
curl -s -o /dev/null --max-time 3 http://10.9.0.2:8000/; check "resumed: rules back (7)" $? 7 7
kill -9 $RUN; wait $RUN 2>/dev/null
curl -s -o /dev/null --max-time 3 http://10.9.0.2:8000/; check "after SIGKILL: new connections pass (0)" $? 0 0
echo "--- run.log events"; grep -vE "^(total|APP|No active| *$)" $W/run.log | grep -v "B/s" | tail -15
jobs -p | xargs -r kill 2>/dev/null; kill $BPID 2>/dev/null; rm -rf $W $D
echo "== $FAIL failed"
[ $FAIL = 0 ]
