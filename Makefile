.PHONY: all ios ios-sim android

ANDROID_ABI ?= arm64-v8a
ANDROID_API ?= 26

all: ios-sim ios android

ios:
	cargo build --release --lib --target aarch64-apple-ios

ios-sim:
	cargo build --release --lib --target aarch64-apple-ios-sim

android:
	cargo ndk -t $(ANDROID_ABI) -P $(ANDROID_API) -o target/jniLibs build --release --lib

web:
	cargo build -p rs-synth --lib --target wasm32-unknown-unknown --profile web
