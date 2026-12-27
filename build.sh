#!/usr/bin/env bash

if [ $# -lt 1 ]; then
    echo "Usage: $0 <py | llvm | test>"
    exit 1
fi

build_type="$1"
echo $build_type

case $build_type in
py)
    echo "Building python package..."
    maturin build
    echo "OK"
    ;;
llvm)
    echo "Building navtive llvm compiler..."
    cargo build --release --features llvm
    echo "OK"
    ;;
test)
    echo "Run test..."
    sh ./test.sh
    ;;
esac
