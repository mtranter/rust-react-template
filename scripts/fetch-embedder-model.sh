#!/usr/bin/env bash
# Fetches the embedder's model (app-embedder, ADR 0058) into a local directory,
# pinned to one Hugging Face revision and checked against its SHA-256s. The
# app never downloads it: dev reads .cache/models, the image bakes it in.
# Usage: scripts/fetch-embedder-model.sh [dir]
set -euo pipefail

DIR="${1:-${APP_EMBEDDER_MODEL_DIR:-$(cd "$(dirname "$0")/.." && pwd)/.cache/models/bge-small-en-v1.5-q}}"
REPO=Qdrant/bge-small-en-v1.5-onnx-Q
REVISION=aa8f8b060edb00e03bfdd08813a2949946c8ba55
FILES=(
  "51f1bd0addd6e859e42c2c8021a5e5461385bb676a649f4b269aa445449f2431 model_optimized.onnx"
  "d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66 tokenizer.json"
  "13582bcf2effc85b7bf3d3f5532e686bc1c9ce86bb009d10f0ec33cbe92299dd config.json"
  "5d5b662e421ea9fac075174bb0688ee0d9431699900b90662acd44b2a350503a special_tokens_map.json"
  "0b29c7bfc889e53b36d9dd3e686dd4300f6525110eaa98c76a5dafceb2029f53 tokenizer_config.json"
)

mkdir -p "$DIR"
for entry in "${FILES[@]}"; do
  sum="${entry%% *}" name="${entry#* }"
  if [ -f "$DIR/$name" ] && echo "$sum  $DIR/$name" | sha256sum -c --status; then
    continue
  fi
  curl -fsSL --retry 3 -o "$DIR/$name.part" "https://huggingface.co/$REPO/resolve/$REVISION/$name"
  echo "$sum  $DIR/$name.part" | sha256sum -c --quiet
  mv "$DIR/$name.part" "$DIR/$name"
done
echo "embedder model in $DIR"
