#!/bin/sh
set -eu
docker build -q -t relay-gate-tests -f tests/gate.Dockerfile tests
docker run --rm --network none -v "$PWD/tests:/work/tests:ro" -v "$PWD/deploy:/work/deploy:ro" -v "$PWD/target/debug/relay:/work/target/debug/relay:ro" relay-gate-tests
