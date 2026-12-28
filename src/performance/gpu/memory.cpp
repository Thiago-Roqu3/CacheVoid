// Read-only DXGI inventory. SharedSystemMemory is a ceiling, not usage.
#define NOMINMAX
#include <cstdint>
#include <windows.h>
#include <dxgi1_2.h>
#include <d3d12.h>
#include <wrl/client.h>
using Microsoft::WRL::ComPtr;
namespace {
struct Module {
    HMODULE lib;
    explicit Module(const wchar_t* name):lib(LoadLibraryExW(name,nullptr,LOAD_LIBRARY_SEARCH_SYSTEM32)){}
    ~Module(){if(lib)FreeLibrary(lib);}
    template<class T> T get(const char* name) const {
        return lib ? reinterpret_cast<T>(GetProcAddress(lib,name)) : nullptr;
    }
};
struct Memory {
    uint64_t dedicated, shared;
    uint32_t vendor, architecture;
    uint32_t luidLow, luidHigh;
    WCHAR name[128];
};
static_assert(sizeof(Memory)==288,"memory ABI");
}
extern "C" UINT tr_gpu_memory(Memory* out,UINT capacity,uint64_t* ram,const WCHAR* path){
    MEMORYSTATUSEX mem{};
    mem.dwLength=sizeof(mem);
    if(GlobalMemoryStatusEx(&mem)){ram[0]=mem.ullTotalPhys;ram[1]=mem.ullAvailPhys;}
    ULARGE_INTEGER freeBytes{};
    if(path && GetDiskFreeSpaceExW(path,&freeBytes,nullptr,nullptr))ram[2]=freeBytes.QuadPart;
    SYSTEM_POWER_STATUS status{};
    if(GetSystemPowerStatus(&status))ram[3]=status.ACLineStatus;
    Module dxgi(L"dxgi.dll"),d3d(L"d3d12.dll");
    auto factory=dxgi.get<decltype(&CreateDXGIFactory1)>("CreateDXGIFactory1");
    auto create=d3d.get<decltype(&D3D12CreateDevice)>("D3D12CreateDevice");
    ComPtr<IDXGIFactory1> f;
    if(!factory || FAILED(factory(IID_PPV_ARGS(&f))))return 0;
    UINT n=0;
    for(UINT index=0;n<capacity && index<64;index++){
        ComPtr<IDXGIAdapter1> gpu;
        if(FAILED(f->EnumAdapters1(index,&gpu)))break;
        DXGI_ADAPTER_DESC1 desc{};
        if(FAILED(gpu->GetDesc1(&desc))||(desc.Flags&DXGI_ADAPTER_FLAG_SOFTWARE))continue;
        auto& m=out[n++];
        m.vendor=desc.VendorId;
        m.luidLow=desc.AdapterLuid.LowPart;
        m.luidHigh=static_cast<UINT>(desc.AdapterLuid.HighPart);
        m.dedicated=desc.DedicatedVideoMemory;
        m.shared=desc.SharedSystemMemory;
        memcpy(m.name,desc.Description,sizeof(m.name));
        ComPtr<ID3D12Device> device;
        D3D12_FEATURE_DATA_ARCHITECTURE arch{};
        if(create && SUCCEEDED(create(gpu.Get(),D3D_FEATURE_LEVEL_11_0,IID_PPV_ARGS(&device))) &&
           SUCCEEDED(device->CheckFeatureSupport(D3D12_FEATURE_ARCHITECTURE,&arch,sizeof(arch))))
            m.architecture=arch.UMA?1:2;
    }
    return n;
}
