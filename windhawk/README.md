# Timy World Clocks for Windhawk

The clocks of Timy as a [Windhawk](https://windhawk.net) mod, in the style of [Micrographics Taskbar Clock](https://windhawk.net/mods/micrographics-taskbar-clock). It works with or without that mod.

The mod runs inside Explorer, so the taskbar makes room for the clocks. `timy.exe` cannot do that, but it needs no Windhawk. Use one or the other.

## Install

1. In Windhawk, choose **Create a New Mod**.
2. Replace the whole text in the editor with [timy-world-clocks.wh.cpp](timy-world-clocks.wh.cpp).
3. Choose **Compile Mod**, then **Exit Editing Mode**.
4. Open the mod's **Settings** tab. Add clocks with **Add new item**.

If the clocks do not appear, the **Log** button in the editor shows why. Disabling the mod removes them.

## Test

`test/` runs the mod's own code in a made-up taskbar, outside of Explorer. It checks the code and draws a range of settings into `test.bmp`. With Windhawk's compiler, in the `test` folder:

```powershell
$bin = "C:\Program Files\Windhawk\Compiler\bin"
Copy-Item "$bin\libc++.dll" "libc++.whl"; Copy-Item "$bin\libunwind.dll" "libunwind.whl"
x86_64-w64-mingw32-windres test.rc -o test.o   # from any mingw-w64, such as llvm-mingw
& "$bin\clang++.exe" -std=c++23 -O2 -DUNICODE -D_UNICODE -DWINVER=0x0A00 -D_WIN32_WINNT=0x0A00 `
  -DNTDDI_VERSION=0x0A000008 -target x86_64-w64-mingw32 -I . test.cpp test.o -o test.exe `
  -lole32 -loleaut32 -lruntimeobject -lgdi32
.\test.exe
```
