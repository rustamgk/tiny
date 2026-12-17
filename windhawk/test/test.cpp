// Runs the mod's own code in a made-up taskbar, outside of Explorer: checks it, and draws a range of
// settings into one picture. See README.md in this folder.

#define WH_MOD_ID L"timy-world-clocks"
#include "../timy-world-clocks.wh.cpp"

#include <windows.ui.xaml.hosting.desktopwindowxamlsource.h>
#include <winrt/Windows.UI.Xaml.Hosting.h>
#include <winrt/Windows.UI.Xaml.Markup.h>

static int g_failures;
static void Check(bool ok, PCWSTR what) {
    if (!ok) {
        g_failures++;
        wprintf(L"FAILED: %s\n", what);
    }
}

static void Pump(int ms) {
    for (ULONGLONG end = GetTickCount64() + ms; GetTickCount64() < end; Sleep(5)) {
        MSG msg;
        while (PeekMessage(&msg, nullptr, 0, 0, PM_REMOVE)) {
            TranslateMessage(&msg);
            DispatchMessage(&msg);
        }
    }
}

using Map = std::map<std::wstring, std::wstring>;

static const Map kDefaults = {
    {L"clocks[0].timeZone", L"Eastern Standard Time"}, {L"clocks[0].name", L"NYC"},
    {L"clocks[1].timeZone", L"GMT Standard Time"},     {L"clocks[1].name", L"LON"},
    {L"clocks[2].timeZone", L"India Standard Time"},   {L"clocks[2].name", L"BLR"},
    {L"clocks[3].timeZone", L"Tokyo Standard Time"},   {L"clocks[3].name", L"TYO"},
    {L"clocks[4].timeZone", L"UTC"},                   {L"clocks[4].name", L"FIFTH"},
    {L"timeFormat", L"HH:mm"},  {L"fontFamily", L"Bahnschrift"}, {L"fontSize", L"12"},
    {L"fontWeight", L"normal"}, {L"fontWidth", L"normal"},       {L"uppercase", L"1"},
};

static Settings Load(const Map& changes) {
    g_testSettings = kDefaults;
    for (auto& [key, value] : changes) {
        g_testSettings[key] = value;
    }
    return LoadSettings();
}

static void TestFormat() {
    SYSTEMTIME time{2026, 12, 4, 17, 0, 5, 9, 0};  // Thursday
    auto is = [&](PCWSTR pattern, PCWSTR expected) {
        std::wstring text = FormatTime(pattern, time).text;
        if (text != expected) {
            g_failures++;
            wprintf(L"FAILED: %s gives '%s', not '%s'\n", pattern, text.c_str(), expected);
        }
    };
    is(L"HH:mm", L"00:05");
    is(L"H:mm:ss", L"0:05:09");
    is(L"h.mm", L"12.05");
    is(L"dd/MM/yyyy yy", L"17/12/2026 26");
    is(L"HH'h'mm", L"00h05");
    is(L"HH 'open", L"00 open");
    is(L"'", L"");
    time.wHour = 23;
    is(L"hh", L"11");
    Check(FormatTime(L"H:s", time).hasSeconds, L"seconds are found");
    Check(!FormatTime(L"HH:mm 's'", time).hasSeconds, L"quoted text is not seconds");
    Check(GetWeekday(time, false).size() >= 2, L"weekday has a name");
    Check(HasDayOfMonth(L"d MMMM") && HasDayOfMonth(L"'on' dd MMM"), L"day of the month is found");
    Check(!HasDayOfMonth(L"dddd MMMM yyyy") && !HasDayOfMonth(L"'d' MMMM"), L"weekday and text are not a day");
    g_settings = Load({{L"clocks[1].timeZone", L"Nowhere"}});
    auto clocks = GetDisplayState().clocks;
    Check(clocks.size() == 4 && clocks[1].name == L"LON" && clocks[1].time == L"--:--" &&
              clocks[0].time != L"--:--",
          L"an unknown zone shows a placeholder");
    Check(Load({}).clocks.size() == 4, L"at most four clocks");
    Check(!ParseColor(L"#12345G") && ParseColor(L"#D71921")->R == 0xD7, L"colors");
}

struct Case {
    PCWSTR title;
    int height;
    bool light;
    bool grid;
    Map changes;
};

static int Run() {
    winrt::init_apartment(winrt::apartment_type::single_threaded);
    TestFormat();

    const Case cases[] = {
        {L"defaults, small taskbar", 32, true, false, {}},
        {L"defaults in a Grid", 32, true, true, {}},
        {L"dark, 48 high", 48, false, false, {{L"fontSize", L"13"}, {L"fontWeight", L"medium"}}},
        {L"light weight, condensed", 48, true, false, {{L"fontWeight", L"light"}, {L"fontWidth", L"condensed"}, {L"fontSize", L"15"}}},
        {L"bold italic Segoe UI, 12 hours", 48, true, true, {{L"fontFamily", L"Segoe UI Variable"}, {L"fontWeight", L"bold"}, {L"italic", L"1"}, {L"timeFormat", L"h:mm tt"}}},
        {L"outlined names, right, Grid", 48, false, true, {{L"nameStyle", L"outlined"}, {L"weekday", L"never"}, {L"position", L"right"}}},
        {L"plain names, always weekday", 48, true, false, {{L"nameStyle", L"plain"}, {L"weekday", L"always"}, {L"position", L"right"}}},
        {L"two rows", 48, true, false, {{L"layout", L"twoRows"}}},
        {L"two rows, three clocks, small", 32, true, false, {{L"layout", L"twoRows"}, {L"clocks[3].timeZone", L""}}},
        {L"name above time, dark", 48, false, false, {{L"layout", L"stacked"}}},
        {L"red pills, seconds, Cascadia Mono", 48, false, false, {{L"pillColor", L"#D71921"}, {L"timeFormat", L"HH:mm:ss"}, {L"fontFamily", L"Cascadia Mono"}}},
        {L"one clock without a name", 48, true, false, {{L"clocks[0].name", L""}, {L"clocks[1].timeZone", L""}}},
    };
    constexpr int kWidth = 900, kRow = 56;

    WNDCLASS wc{};
    wc.lpfnWndProc = DefWindowProc;
    wc.lpszClassName = L"TimyModTest";
    RegisterClass(&wc);
    HWND window = CreateWindowEx(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, wc.lpszClassName, L"", WS_POPUP, 0, 0,
                                 kWidth, 48, nullptr, nullptr, nullptr, nullptr);
    auto manager = Hosting::WindowsXamlManager::InitializeForCurrentThread();
    Hosting::DesktopWindowXamlSource source;
    auto native = source.as<IDesktopWindowXamlSourceNative>();
    winrt::check_hresult(native->AttachToWindow(window));
    HWND island;
    winrt::check_hresult(native->get_WindowHandle(&island));
    ShowWindow(window, SW_SHOWNOACTIVATE);

    HDC screen = GetDC(nullptr);
    HDC sheet = CreateCompatibleDC(screen);
    BITMAPINFO info{{sizeof(BITMAPINFOHEADER), kWidth, -kRow * static_cast<int>(std::size(cases)), 1, 32}, {}};
    void* bits;
    SelectObject(sheet, CreateDIBSection(sheet, &info, DIB_RGB_COLORS, &bits, nullptr, 0));

    int row = 0;
    for (const auto& c : cases) {
        wprintf(L"%s\n", c.title);
        SetWindowPos(window, nullptr, 0, 0, kWidth, c.height, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOMOVE);
        SetWindowPos(island, nullptr, 0, 0, kWidth, c.height, SWP_NOZORDER | SWP_SHOWWINDOW);

        std::wstring ink = c.light ? L"#FF000000" : L"#FFFFFFFF";
        std::wstring panel = c.grid ? L"Grid" : L"StackPanel";
        auto cell = [&](int i) { return c.grid ? L" Grid.Column=\"" + std::to_wstring(i) + L"\"" : L""; };
        std::wstring xaml =
            L"<Grid xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" "
            L"xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\" Background=\"" +
            std::wstring(c.light ? L"#D3E2E6" : L"#202020") + L"\"><" + panel +
            L" x:Name=\"SystemTrayFrameGrid\" HorizontalAlignment=\"Right\"" +
            (c.grid ? L"><Grid.ColumnDefinitions><ColumnDefinition Width=\"Auto\"/><ColumnDefinition "
                      L"Width=\"Auto\"/><ColumnDefinition Width=\"Auto\"/></Grid.ColumnDefinitions>"
                    : L" Orientation=\"Horizontal\">") +
            L"<TextBlock x:Name=\"MainStack\" Text=\"icons\" Foreground=\"" + ink +
            L"\" VerticalAlignment=\"Center\" Margin=\"8,0\"" + cell(0) + L"/><Border" + cell(1) +
            L" x:Name=\"NotificationCenterButton\" Margin=\"3,0,1,0\" Background=\"#4080A0FF\"><TextBlock "
            L"x:Name=\"TimeInnerTextBlock\" Text=\"THU 17 DEC 01:02\" Foreground=\"" + ink +
            L"\" FontFamily=\"Bahnschrift\" FontSize=\"12\" VerticalAlignment=\"Center\"/></Border><Border" +
            cell(2) + L" Width=\"12\" Background=\"#40808080\"/></" + panel + L"></Grid>";
        auto content = Markup::XamlReader::Load(xaml).as<Controls::Grid>();
        source.Content(content);
        Pump(150);

        // Start with the opposite position, to test moving the clocks too.
        Settings settings = Load(c.changes);
        g_settings = settings;
        g_settings.atRight = !settings.atRight;
        Check(AttachToTaskbar(window, content), L"the clocks are added");
        auto& instance = g_instances->back();
        UpdateInstance(instance, GetDisplayState());
        Pump(50);
        g_settings = settings;
        g_settingsGeneration++;
        PlaceRoot(instance);
        instance.anchor.Margin(instance.anchorMargin);
        UpdateInstance(instance, GetDisplayState());
        Pump(250);

        auto span = [&](FrameworkElement const& e) {
            double x = e.TransformToVisual(content).TransformPoint({0, 0}).X;
            return std::pair{x, x + e.ActualWidth()};
        };
        auto clocks = span(instance.root);
        auto anchor = span(instance.anchor);
        auto icons = span(FindChildByName(content, L"MainStack", 5));
        Check(instance.root.ActualWidth() > 20, L"the clocks have a size");
        Check(settings.atRight ? clocks.first >= anchor.second : clocks.second <= anchor.first,
              L"the clocks are on the right side of the taskbar clock");
        Check(clocks.first >= icons.second, L"the clocks do not cover the tray icons");
        Check(instance.root.ActualHeight() <= c.height, L"the clocks fit the taskbar");
        wprintf(L"  %.0f x %.0f\n", instance.root.ActualWidth(), instance.root.ActualHeight());

        HDC shot = CreateCompatibleDC(screen);
        HBITMAP bitmap = CreateCompatibleBitmap(screen, kWidth, c.height);
        SelectObject(shot, bitmap);
        PrintWindow(window, shot, 2 /* PW_RENDERFULLCONTENT */);
        BitBlt(sheet, 0, row++ * kRow, kWidth, c.height, shot, 0, 0, SRCCOPY);
        DeleteDC(shot);
        DeleteObject(bitmap);

        // Settings that change while there is no taskbar wait for the clocks to start.
        unsigned generation = g_settingsGeneration;
        Load({{L"clocks[0].name", L"NEW"}, {L"position", settings.atRight ? L"left" : L"right"}});
        Wh_ModSettingsChanged();
        Check(g_settingsGeneration == generation, L"the settings are not applied on the wrong thread");
        StartClockUi();
        Check(g_settingsGeneration == generation + 1 && g_settings.clocks[0].name == L"NEW",
              L"waiting settings are applied");
        Pump(100);
        clocks = span(instance.root);
        anchor = span(instance.anchor);
        Check(g_settings.atRight ? clocks.first >= anchor.second : clocks.second <= anchor.first,
              L"the clocks moved to the other side");

        // The clocks follow the color of the taskbar clock at once.
        g_startupScansLeft = 0;
        OnTimerTick();
        winrt::Windows::UI::Color green{0xFF, 0x00, 0x80, 0x00};
        FindChildByName(content, L"TimeInnerTextBlock", 9)
            .as<Controls::TextBlock>()
            .Foreground(Media::SolidColorBrush(green));
        Pump(200);
        Check(instance.timeTexts[0].Foreground().as<Media::SolidColorBrush>().Color() == green,
              L"the color follows the taskbar clock");
        g_timer.Stop();
        g_timer = nullptr;

        auto button = instance.anchor;
        auto tray = instance.tray;
        RestoreInstance(instance);
        g_instances->clear();
        Check(button.Margin() == Thickness{3, 0, 1, 0}, L"the margin is restored");
        Check(tray.Children().Size() == 3, L"the clocks are removed");
    }

    GdiFlush();
    DWORD size = kWidth * 4 * kRow * static_cast<DWORD>(std::size(cases));
    BITMAPFILEHEADER header{0x4D42, 54 + size, 0, 0, 54};
    if (FILE* file = fopen("test.bmp", "wb")) {
        fwrite(&header, sizeof(header), 1, file);
        fwrite(&info.bmiHeader, sizeof(info.bmiHeader), 1, file);
        fwrite(bits, size, 1, file);
        fclose(file);
    }

    wprintf(g_failures ? L"%d checks failed\n" : L"all checks passed\n", g_failures);
    fflush(stdout);
    // Ends here, because XAML does not shut down cleanly in a program without a message loop.
    TerminateProcess(GetCurrentProcess(), g_failures != 0);
    return g_failures != 0;
}

int main() {
    try {
        return Run();
    } catch (winrt::hresult_error const& e) {
        wprintf(L"FAILED: %08X %s\n", static_cast<unsigned>(e.code()), e.message().c_str());
        return 1;
    }
}
