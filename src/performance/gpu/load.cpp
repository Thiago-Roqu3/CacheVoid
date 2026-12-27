// Short, independently verifiable Direct3D batches on the selected PCI adapter.
// No clock control here. Keep GPU work bounded between safety checks.
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <d3dcompiler.h>
#include <d3dkmthk.h>
#include <wrl/client.h>
#include <new>
using Microsoft::WRL::ComPtr;

namespace {
struct Module {
    HMODULE handle;
    explicit Module(const wchar_t* name) : handle(LoadLibraryExW(name, nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32)) {}
    ~Module() { if (handle) FreeLibrary(handle); }
    template<class T> T get(const char* symbol) {
        return handle ? reinterpret_cast<T>(GetProcAddress(handle, symbol)) : nullptr;
    }
};

bool matches(IDXGIAdapter1* adapter, UINT bus, UINT slot) {
    DXGI_ADAPTER_DESC1 desc{};
    if (FAILED(adapter->GetDesc1(&desc)) || desc.VendorId != 0x10de ||
        (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE)) return false;
    D3DKMT_OPENADAPTERFROMLUID open{};
    open.AdapterLuid = desc.AdapterLuid;
    if (D3DKMTOpenAdapterFromLuid(&open) != 0) return false;
    D3DKMT_ADAPTERADDRESS addr{};
    D3DKMT_QUERYADAPTERINFO info{open.hAdapter, KMTQAITYPE_ADAPTERADDRESS, &addr, sizeof(addr)};
    auto status = D3DKMTQueryAdapterInfo(&info);
    D3DKMT_CLOSEADAPTER close{open.hAdapter};
    D3DKMTCloseAdapter(&close);
    return status == 0 && addr.BusNumber == bus && addr.DeviceNumber == slot && addr.FunctionNumber == 0;
}

constexpr UINT elements = 65536;
const char shader[] = R"(
RWStructuredBuffer<uint> outputData : register(u0);
[numthreads(128,1,1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint x = id.x + 1;
    [loop] for (uint i = 0; i < 1024; i++) {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
    }
    outputData[id.x] = x;
})";

struct Load {
    Module dxgi{L"dxgi.dll"}, d3d{L"d3d11.dll"}, compiler{L"d3dcompiler_47.dll"};
    ComPtr<ID3D11Device> device;
    ComPtr<ID3D11DeviceContext> context;
    ComPtr<ID3D11Buffer> output, staging;
    ComPtr<ID3D11UnorderedAccessView> view;
    UINT expected[elements];

    bool init(UINT bus, UINT slot) {
        auto factoryFn = dxgi.get<decltype(&CreateDXGIFactory1)>("CreateDXGIFactory1");
        auto deviceFn = d3d.get<decltype(&D3D11CreateDevice)>("D3D11CreateDevice");
        auto compile = compiler.get<decltype(&D3DCompile)>("D3DCompile");
        ComPtr<IDXGIFactory1> factory;
        if (!factoryFn || !deviceFn || !compile || FAILED(factoryFn(IID_PPV_ARGS(&factory)))) return false;
        ComPtr<IDXGIAdapter1> adapter;
        for (UINT i = 0; ; ++i) {
            if (FAILED(factory->EnumAdapters1(i, adapter.ReleaseAndGetAddressOf()))) return false;
            if (matches(adapter.Get(), bus, slot)) break;
        }
        const D3D_FEATURE_LEVEL level = D3D_FEATURE_LEVEL_11_0;
        if (FAILED(deviceFn(adapter.Get(), D3D_DRIVER_TYPE_UNKNOWN, nullptr, 0, &level, 1,
                            D3D11_SDK_VERSION, &device, nullptr, &context))) return false;
        ComPtr<ID3DBlob> bytes;
        ComPtr<ID3D11ComputeShader> cs;
        if (FAILED(compile(shader, sizeof(shader)-1, nullptr, nullptr, nullptr, "main", "cs_5_0",
                           0, 0, &bytes, nullptr)) ||
            FAILED(device->CreateComputeShader(bytes->GetBufferPointer(), bytes->GetBufferSize(), nullptr, &cs))) return false;
        D3D11_BUFFER_DESC desc{sizeof(expected), D3D11_USAGE_DEFAULT, D3D11_BIND_UNORDERED_ACCESS,
                               0, D3D11_RESOURCE_MISC_BUFFER_STRUCTURED, sizeof(UINT)};
        if (FAILED(device->CreateBuffer(&desc, nullptr, &output)) ||
            FAILED(device->CreateUnorderedAccessView(output.Get(), nullptr, &view))) return false;
        desc = {sizeof(expected), D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ, 0, 0};
        if (FAILED(device->CreateBuffer(&desc, nullptr, &staging))) return false;
        context->CSSetShader(cs.Get(), nullptr, 0);
        context->CSSetUnorderedAccessViews(0, 1, view.GetAddressOf(), nullptr);
        for (UINT j = 0; j < elements; ++j) {
            UINT x = j + 1;
            for (UINT i = 0; i < 1024; ++i) {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
            }
            expected[j] = x;
        }
        return true;
    }
};
}

extern "C" void* tr_load_create(UINT bus, UINT slot) {
    auto load = new(std::nothrow) Load;
    if (load && load->init(bus, slot)) return load;
    delete load;
    return nullptr;
}
extern "C" void tr_load_destroy(void* ptr) { delete static_cast<Load*>(ptr); }
extern "C" int tr_load_check(void* ptr) {
    auto& l = *static_cast<Load*>(ptr);
    // Clear first so a skipped dispatch cannot pass with stale data.
    const UINT zero[4]{};
    l.context->ClearUnorderedAccessViewUint(l.view.Get(), zero);
    l.context->Dispatch(elements / 128, 1, 1);
    l.context->CopyResource(l.staging.Get(), l.output.Get());
    D3D11_MAPPED_SUBRESOURCE map{};
    if (FAILED(l.context->Map(l.staging.Get(), 0, D3D11_MAP_READ, 0, &map))) return 0;
    const bool ok = memcmp(map.pData, l.expected, sizeof(l.expected)) == 0;
    l.context->Unmap(l.staging.Get(), 0);
    return ok;
}

// Read-only WDDM telemetry. No assumptions about dedicated memory on UMA.
struct SensorRow {
    WCHAR name[128];
    UINT vendor, temp, core, memory, rpm;
};
extern "C" UINT tr_sensors(SensorRow* rows, UINT capacity, UINT vendor) {
    Module dxgi(L"dxgi.dll");
    auto create = dxgi.get<decltype(&CreateDXGIFactory1)>("CreateDXGIFactory1");
    ComPtr<IDXGIFactory1> factory;
    if (!create || FAILED(create(IID_PPV_ARGS(&factory)))) return 0;
    UINT count = 0;
    for (UINT i=0; count<capacity; ++i) {
        ComPtr<IDXGIAdapter1> adapter;
        if (FAILED(factory->EnumAdapters1(i, &adapter))) break;
        DXGI_ADAPTER_DESC1 desc{};
        if (FAILED(adapter->GetDesc1(&desc)) || desc.VendorId!=vendor ||
            (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE)) continue;
        SensorRow& row=rows[count++];
        memcpy(row.name, desc.Description, sizeof(row.name));
        row.vendor=desc.VendorId;
        D3DKMT_OPENADAPTERFROMLUID open{};
        open.AdapterLuid=desc.AdapterLuid;
        if (D3DKMTOpenAdapterFromLuid(&open)!=0) continue;
        D3DKMT_NODE_PERFDATA node{};
        D3DKMT_QUERYADAPTERINFO query{open.hAdapter,KMTQAITYPE_NODEPERFDATA,&node,sizeof(node)};
        if (D3DKMTQueryAdapterInfo(&query)==0) row.core=UINT(node.Frequency/1000000);
        D3DKMT_ADAPTER_PERFDATA data{};
        query={open.hAdapter,KMTQAITYPE_ADAPTERPERFDATA,&data,sizeof(data)};
        if (D3DKMTQueryAdapterInfo(&query)==0) {
            row.temp=data.Temperature;
            row.memory=UINT(data.MemoryFrequency/1000000);
            row.rpm=data.FanRPM;
        }
        D3DKMT_CLOSEADAPTER close{open.hAdapter};
        D3DKMTCloseAdapter(&close);
    }
    return count;
}
