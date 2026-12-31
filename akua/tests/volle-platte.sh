# Volle Platte: Die Cloud liegt auf einem kleinen Abbild, das vollläuft und wieder frei wird.
AKUA_REPO=$(cd "$(dirname "$0")/.." && pwd)
H=$(cd "$(dirname "$0")/.." && pwd); A=$H/target/release/akua; W=$(mktemp -d /private/tmp/voll.XXXX); hdiutil create -quiet -size 260m -fs APFS -volname akuavoll $W/bild.dmg; hdiutil attach -quiet -nobrowse -mountpoint $W/platte $W/bild.dmg
export AKUA_HOME=$W/platte/heim; mkdir $AKUA_HOME; cd "$H"/examples/laden; $A up | head -1; $A deploy | head -1; P() { cat $AKUA_HOME/cloud/app; }
b() { curl -s -m 4 -o /dev/null -w '%{http_code}' -H 'Host: laden.localhost' http://$(P)/ -d nr=$1; }; z() { curl -s -m 4 -H 'Host: laden.localhost' http://$(P)/ | grep -oE '[0-9]+ Bestellung' | head -1; }
gut=0; for i in $(seq 20); do [ "$(b $i)" -lt 400 ] && gut=$((gut+1)); done; echo "vorher bestätigt: $gut"
dd if=/dev/zero of=$W/platte/muell bs=1m 2>/dev/null; dd if=/dev/zero of=$W/platte/muell2 bs=1k 2>/dev/null; df -h $W/platte | tail -1 | awk '{print "frei: "$4}'
for i in $(seq 21 60); do c=$(b $i); [ "$c" != 000 ] && [ "$c" -lt 400 ] && gut=$((gut+1)); sleep 0.3; done; echo "auch bei voller Platte bestätigt, zusammen: $gut"; pkill -KILL -f "$W/platte/heim/cloud/programm/cello"; sleep 12
rm $W/platte/muell $W/platte/muell2; s=$(date +%s); for i in $(seq 60); do [ -n "$(z)" ] && break; sleep .5; done; echo "nach dem Freiräumen von selbst wieder da nach $(( $(date +%s)-s )) s: $(z), bestätigt waren $gut"
$A down; hdiutil detach -quiet $W/platte; rm -rf $W
