#!/bin/sh
# Downloads the speech and translation models (about 105 MB) into models/ and checks them.
set -e
cd "$(dirname "$0")/.."; mkdir -p models; cd models
asr=https://raw.githubusercontent.com/dkaraush/tinyasr/8bdecc4d2bdd3eb53f3c7961372f8b102ea86dd0/models
mt=https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/translations-models
ok() { echo "$2 *$1" | sha256sum -c - >/dev/null 2>&1; }
get() { # name, sha256, address
  if ok "$1" "$2"; then echo "$1: already here"; return; fi
  echo "$1: downloading"
  case $3 in *.gz) curl -fL --retry 3 -sS "$3" | gunzip > "$1.part";; *) curl -fL --retry 3 -sS "$3" -o "$1.part";; esac
  mv "$1.part" "$1"
  ok "$1" "$2" || { echo "$1 is not the expected file" >&2; rm "$1"; exit 1; }
}
get hi-mr-ur.tzf    8b936c34c4aa1857425c016e5e304db87419129d3509835fd539ade5ddd4a133 $asr/hi-mr-ur.tzf.gz
get en-es-it-pt.tzf 93d31b5893148bc52012611ad0075fd84d1b51eee5b32bac8fca39fa1c8afdf3 $asr/en-es-it-pt.tzf.gz
get silero_vad.onnx f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31 $asr/silero_vad.onnx.gz
get tinylid.bin     fd4535843d26625a3267b5ca269e145007c62188da718672930bb409653e64bc $asr/tinylid.bin.gz
get tinypar.tpar    0a1d94dd4580a67ba3a38946ff66681e2640bf02e411604410a12b6103896ac9 $asr/tinypar.tpar.gz
get hien.bin        c82fd6ed3794b79fb9dde0718a22324502a408a9eca73497b5d0a4b8024ec6de $mt/fe8b6e35-403a-493d-996a-4842e86cf9b7.bin
get hien.spm        9cbc02094ac2ebd75211b3bb6789a9d6fa112ce3c08e897f1645f18b21fbab00 $mt/ab2371ea-810c-4dcb-bedf-35fb9e07696a.spm
get enhi.bin        18682fa6aa1c1b2f78a6fcbcb354755094d623e65436ef7821720c5213e11a49 $mt/32ad63e2-0283-4c87-8fa8-d843c322c87b.bin
get enhi.spm        8017cbf812bae400794c424699b89de90db06ac7a4ca67a420013a9f68b270c1 $mt/5d4cb145-1f61-4913-973f-d7643c06b917.spm
