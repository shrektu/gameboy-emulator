#!/bin/sh
set -eu

TEST_ROMS_VERSION="v7.0"
TEST_ROMS_URL="https://github.com/c-sp/game-boy-test-roms/releases/download/${TEST_ROMS_VERSION}/game-boy-test-roms-${TEST_ROMS_VERSION}.zip"
TEST_ROMS_SHA256="b9a9d7a1075aa35a3d07c07c34974048672d8520dca9e07a50178f5860c3832c"

SM83_COMMIT="f9c30210245dd691661db39f5ace022c465ecc2f"
SM83_URL="https://codeload.github.com/SingleStepTests/sm83/tar.gz/${SM83_COMMIT}"

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST_ROOT="${REPO_ROOT}/test-roms"
ROMS_DIR="${DEST_ROOT}/game-boy-test-roms"
SM83_DIR="${DEST_ROOT}/sm83"

mkdir -p "${DEST_ROOT}"

TMP_DIR="$(mktemp -d "${DEST_ROOT}/.tmp.XXXXXX")"
trap 'rm -rf "${TMP_DIR}"' EXIT

ROMS_PIN="${TEST_ROMS_VERSION}:${TEST_ROMS_SHA256}"
SM83_PIN="${SM83_COMMIT}"

if [ ! -f "${ROMS_DIR}/.pin" ] || [ "$(cat "${ROMS_DIR}/.pin")" != "${ROMS_PIN}" ]; then
    ROMS_ZIP="${TMP_DIR}/game-boy-test-roms.zip"
    ROMS_STAGE="${TMP_DIR}/game-boy-test-roms"
    curl -fsSL -o "${ROMS_ZIP}" "${TEST_ROMS_URL}"
    printf '%s  %s\n' "${TEST_ROMS_SHA256}" "${ROMS_ZIP}" | sha256sum -c -
    mkdir -p "${ROMS_STAGE}"
    unzip -q "${ROMS_ZIP}" -d "${ROMS_STAGE}"
    printf '%s\n' "${ROMS_PIN}" > "${ROMS_STAGE}/.pin"
    rm -rf "${ROMS_DIR}"
    mv "${ROMS_STAGE}" "${ROMS_DIR}"
fi

if [ ! -f "${SM83_DIR}/.pin" ] || [ "$(cat "${SM83_DIR}/.pin")" != "${SM83_PIN}" ]; then
    SM83_TAR="${TMP_DIR}/sm83.tar.gz"
    SM83_STAGE="${TMP_DIR}/sm83"
    curl -fsSL -o "${SM83_TAR}" "${SM83_URL}"
    mkdir -p "${SM83_STAGE}"
    tar -xzf "${SM83_TAR}" -C "${SM83_STAGE}" --strip-components=1
    printf '%s\n' "${SM83_PIN}" > "${SM83_STAGE}/.pin"
    rm -rf "${SM83_DIR}"
    mv "${SM83_STAGE}" "${SM83_DIR}"
fi
