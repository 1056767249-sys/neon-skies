# raylib on Windows links the static C runtime, matching the game's own
# `+crt-static`, so the package needs no Visual C++ redistributable.
# Set only for x86_64-pc-windows-msvc, through .cargo/config.toml.

set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
