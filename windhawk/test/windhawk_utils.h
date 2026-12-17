// Stand-in for Windhawk's header: settings come from a map, and nothing is hooked.
#pragma once

#include <windows.h>

#include <cstdio>
#include <map>
#include <string>
#include <string_view>
#include <type_traits>

inline std::map<std::wstring, std::wstring> g_testSettings;

#define Wh_Log(message, ...) \
    (wprintf(L"  log: " message L"\n" __VA_OPT__(, ) __VA_ARGS__), fflush(stdout))

template <typename... Args>
std::wstring TestSetting(PCWSTR name, Args... args) {
    WCHAR key[100];
    swprintf(key, ARRAYSIZE(key), name, args...);
    auto it = g_testSettings.find(key);
    return it == g_testSettings.end() ? L"" : it->second;
}

template <typename... Args>
int Wh_GetIntSetting(PCWSTR name, Args... args) {
    return _wtoi(TestSetting(name, args...).c_str());
}

namespace WindhawkUtils {
struct StringSetting {
    std::wstring value;
    template <typename... Args>
    static StringSetting make(PCWSTR name, Args... args) {
        return {TestSetting(name, args...)};
    }
    PCWSTR get() const { return value.c_str(); }
};

struct SYMBOL_HOOK {
    template <typename T>
    SYMBOL_HOOK(std::initializer_list<std::wstring_view>, T**, std::type_identity_t<T*> = nullptr, bool = false) {}
};
inline bool HookSymbols(HMODULE, const SYMBOL_HOOK*, size_t) {
    return true;
}
}  // namespace WindhawkUtils
