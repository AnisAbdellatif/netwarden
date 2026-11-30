.PHONY: run
# Signed debug build of the macOS app, installed to /Applications, then launched.
run:
	macos/build.sh
	open /Applications/NetWarden.app
