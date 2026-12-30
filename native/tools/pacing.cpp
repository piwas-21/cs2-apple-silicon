// Standalone synthetic D3D11 test. No Steam, game files, hooks or input.
// Cross-compile with MinGW-w64. This is never included in the Mac app.
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <wrl/client.h>
#include <algorithm>
#include <array>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <numeric>
#include <string>

using Microsoft::WRL::ComPtr;

static void check(HRESULT hr) {
    if (hr != S_OK) {
        std::fprintf(stderr, "D3D error 0x%08lx\n", static_cast<unsigned long>(hr));
        std::exit(1);
    }
}

static ComPtr<ID3DBlob> compile(const std::string& code, const char* profile) {
    ComPtr<ID3DBlob> shader, error;
    HRESULT hr = D3DCompile(code.data(), code.size(), nullptr, nullptr, nullptr, "main",
                            profile, 0, 0, &shader, &error);
    if (FAILED(hr) && error)
        std::fwrite(error->GetBufferPointer(), 1, error->GetBufferSize(), stderr);
    check(hr);
    return shader;
}

static double milliseconds() {
    static const double scale = [] {
        LARGE_INTEGER freq;
        QueryPerformanceFrequency(&freq);
        return 1000.0 / freq.QuadPart;
    }();
    LARGE_INTEGER ticks;
    QueryPerformanceCounter(&ticks);
    return ticks.QuadPart * scale;
}

int main() {
    constexpr int width = 1280, height = 720;
    HWND window = CreateWindowExW(WS_EX_NOACTIVATE, L"STATIC", L"CS2Kit graphics test",
        WS_POPUP, 24, 40, width, height, nullptr, nullptr, nullptr, nullptr);
    if (!window) return 1;
    ShowWindow(window, SW_SHOWNOACTIVATE);
    DXGI_SWAP_CHAIN_DESC desc{};
    desc.BufferDesc.Width = width;
    desc.BufferDesc.Height = height;
    desc.BufferDesc.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    desc.SampleDesc.Count = 1;
    desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    desc.BufferCount = 2;
    desc.OutputWindow = window;
    desc.Windowed = TRUE;
    desc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;
    ComPtr<IDXGISwapChain> swap;
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> ctx;
    check(D3D11CreateDeviceAndSwapChain(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, 0,
        nullptr, 0, D3D11_SDK_VERSION, &desc, &swap, &device, nullptr, &ctx));
    ComPtr<ID3D11Texture2D> back;
    check(swap->GetBuffer(0, IID_PPV_ARGS(&back)));
    ComPtr<ID3D11RenderTargetView> view;
    check(device->CreateRenderTargetView(back.Get(), nullptr, &view));
    auto vs = compile("float4 main(uint n:SV_VertexID):SV_Position {"
                      "return float4((n==1)?3.0:-1.0,(n==2)?-3.0:1.0,0.0,1.0);}","vs_5_0");
    ComPtr<ID3D11VertexShader> vertex;
    check(device->CreateVertexShader(vs->GetBufferPointer(), vs->GetBufferSize(), nullptr, &vertex));
    ctx->VSSetShader(vertex.Get(), nullptr, 0);
    ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    D3D11_VIEWPORT viewport{0,0,width,height,0,1};
    ctx->RSSetViewports(1,&viewport);
    std::array<ComPtr<ID3DBlob>, 32> bytecode;
    for (size_t i = 0; i < bytecode.size(); ++i) {
        std::string source = "float4 main(float4 p:SV_Position):SV_Target {"
            "float2 uv=p.xy/float2(1280.0,720.0); float v=uv.x*uv.y;";
        for (int j = 0; j < 20; ++j)
            source += "v=frac(v*1.53+uv.x*0.2+uv.y*0.3);";
        source += "return float4(uv.x*0.13,0.1+uv.y*0.1,v*0.03+0." +
                  std::to_string(300 + i) + ",1.0);}";
        bytecode[i] = compile(source, "ps_5_0");
    }
    auto draw = [&](ID3D11PixelShader* pixel) {
        MSG msg;
        while (PeekMessage(&msg, nullptr, 0, 0, PM_REMOVE)) {
            if (msg.message == WM_QUIT) std::exit(2);
            DispatchMessage(&msg);
        }
        ctx->OMSetRenderTargets(1, view.GetAddressOf(), nullptr);
        ctx->PSSetShader(pixel, nullptr, 0);
        ctx->Draw(3, 0);
        check(swap->Present(0, 0));
    };
    std::array<ComPtr<ID3D11PixelShader>, 32> shaders;
    double start = milliseconds();
    for (size_t i = 0; i < shaders.size(); ++i) {
        check(device->CreatePixelShader(bytecode[i]->GetBufferPointer(),
              bytecode[i]->GetBufferSize(), nullptr, &shaders[i]));
        draw(shaders[i].Get());
    }
    std::printf("first_use_ms,%.3f\n", milliseconds() - start);
    std::puts("run,fps,p50_ms,p99_ms,over_50ms");
    for (int run = -3; run < 5; ++run) {
        std::array<double, 180> times;
        double last = milliseconds();
        for (size_t f = 0; f < times.size(); ++f) {
            draw(shaders[f % shaders.size()].Get());
            const double now = milliseconds();
            times[f] = now - last;
            last = now;
        }
        std::sort(times.begin(), times.end());
        const double total = std::accumulate(times.begin(), times.end(), 0.0);
        std::printf("%d,%.2f,%.3f,%.3f,%d\n", run, 1000 * times.size() / total,
                    times[89], times[178], static_cast<int>(std::count_if(
                        times.begin(), times.end(), [](double ms) { return ms > 50; })));
        std::fflush(stdout);
    }
    ctx->ClearState();
    DestroyWindow(window);
}
