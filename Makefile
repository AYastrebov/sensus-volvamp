# The build is the kit's: kit/app.mk has the targets (make, make test, make run, make dist).
# make KIT=../sensus-kit   with a kit that is being changed, instead of the pinned one
KIT ?= kit
include $(KIT)/app.mk
# VolvAmp's own skin, and what other skins lack: it is part of the program
$(RUST_LIB): build/base.wal fonts/LiberationSans-Regular.ttf
build/base.wal: tools/make-base.py $(wildcard base/*.xml) | build
	uv run --no-project --python 3.13 --with pillow tools/make-base.py $@
