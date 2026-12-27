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

bool matches(IDXGIAdapter1* adapter, UINT bus, UINT slot, UINT vendor) {
    DXGI_ADAPTER_DESC1 desc{};
    if (FAILED(adapter->GetDesc1(&desc)) || desc.VendorId != vendor ||
        (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE)) return false;
    if(vendor==0x8086) return desc.AdapterLuid.LowPart==bus && UINT(desc.AdapterLuid.HighPart)==slot;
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

    bool init(UINT bus, UINT slot, UINT vendor) {
        auto factoryFn = dxgi.get<decltype(&CreateDXGIFactory1)>("CreateDXGIFactory1");
        auto deviceFn = d3d.get<decltype(&D3D11CreateDevice)>("D3D11CreateDevice");
        auto compile = compiler.get<decltype(&D3DCompile)>("D3DCompile");
        ComPtr<IDXGIFactory1> factory;
        if (!factoryFn || !deviceFn || !compile || FAILED(factoryFn(IID_PPV_ARGS(&factory)))) return false;
        ComPtr<IDXGIAdapter1> adapter;
        for (UINT i = 0; ; ++i) {
            if (FAILED(factory->EnumAdapters1(i, adapter.ReleaseAndGetAddressOf()))) return false;
            if (matches(adapter.Get(), bus, slot, vendor)) break;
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

extern "C" void* tr_load_create(UINT bus, UINT slot, UINT vendor) {
    auto load = new(std::nothrow) Load;
    if (load && load->init(bus, slot, vendor)) return load;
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

#include "../../../vendor/igcl/igcl_api.h"
#include <cmath>
namespace {
struct Intel {
    Module lib{L"ControlLib.dll"};
    ctl_api_handle_t api{};
    ctl_device_adapter_handle_t device{};
#define IGCL(fn) decltype(&ctl##fn) fn=lib.get<decltype(&ctl##fn)>("ctl" #fn)
    IGCL(Init);
    IGCL(Close);
    IGCL(EnumerateDevices);
    IGCL(GetDeviceProperties);
    IGCL(OverclockGetProperties);
    IGCL(OverclockWaiverSet);
    IGCL(OverclockGpuFrequencyOffsetGetV2);
    IGCL(OverclockGpuFrequencyOffsetSetV2);
    IGCL(PowerTelemetryGet);
#undef IGCL
    ~Intel(){ if(api) Close(api); }
    bool init(UINT index,ctl_device_adapter_properties_t& desc,LUID& luid,UINT* total){
        if(!Init || !Close || !EnumerateDevices || !GetDeviceProperties || !OverclockGetProperties ||
           !OverclockWaiverSet || !OverclockGpuFrequencyOffsetGetV2 || !OverclockGpuFrequencyOffsetSetV2 || !PowerTelemetryGet) return false;
        ctl_init_args_t args{};
        args.Size=sizeof(args);
        args.AppVersion=CTL_IMPL_VERSION;
        args.flags=CTL_INIT_FLAG_USE_LEVEL_ZERO;
        if(Init(&args,&api)!=CTL_RESULT_SUCCESS || !api) return false;
        ctl_device_adapter_handle_t list[16]{};
        UINT count=0;
        if(EnumerateDevices(api,&count,nullptr)||count>16)return false;
        *total=count;
        if(index>=count||
           EnumerateDevices(api,&count,list)||index>=count) return false;
        device=list[index];
        desc.Size=sizeof(desc);
        desc.pDeviceID=&luid;
        desc.device_id_size=sizeof(luid);
        return device && !GetDeviceProperties(device,&desc) && desc.pci_vendor_id==0x8086 &&
            desc.device_type==CTL_DEVICE_TYPE_GRAPHICS && (luid.LowPart||luid.HighPart);
    }
};
}
struct IntelId { UINT lo,hi; char name[100]; };
extern "C" void* tr_intel_open(UINT index,IntelId* id,UINT* total){
    auto p=new(std::nothrow) Intel;
    ctl_device_adapter_properties_t desc{};
    LUID luid{};
    if(!p || !p->init(index,desc,luid,total)){delete p;return nullptr;}
    id->lo=luid.LowPart;id->hi=UINT(luid.HighPart);
    memcpy(id->name,desc.name,100);
    return p;
}
extern "C" void tr_intel_close(Intel* p){delete p;}
extern "C" int tr_intel_read(Intel* p,int* current,int* ceiling){
    ctl_oc_properties_t props{};
    props.Size=sizeof(props);
    if(p->OverclockGetProperties(p->device,&props)||!props.bSupported)return 0;
    auto& c=props.gpuFrequencyOffset;
    double offset=0;
    if(!c.bSupported || c.units!=CTL_UNITS_FREQUENCY_MHZ || c.Default!=0 ||
       !(c.min<=0 && c.max>=15 && c.step>=0.01 && c.step<=15) || fmod(15.,c.step)!=0 ||
       p->OverclockGpuFrequencyOffsetGetV2(p->device,&offset) || !std::isfinite(offset) ||
       offset<0 || offset>60 || floor(offset)!=offset)return 0;
    *current=int(offset);*ceiling=c.max>=60?60:int(c.max);
    return 1;
}
extern "C" int tr_intel_accept(Intel* p){return !p->OverclockWaiverSet(p->device);}
extern "C" int tr_intel_set(Intel* p,int mhz){
    return mhz>=0 && mhz<=60 && mhz%15==0 && !p->OverclockGpuFrequencyOffsetSetV2(p->device,mhz);
}
extern "C" int tr_intel_sample(Intel* p,double* values){
    ctl_power_telemetry_t t{};
    t.Size=sizeof(t);
    if(p->PowerTelemetryGet(p->device,&t))return 0;
    auto get=[](const ctl_oc_telemetry_item_t& item,ctl_units_t units,double& out){
        if(!item.bSupported||item.type!=CTL_DATA_TYPE_DOUBLE||item.units!=units)return false;
        out=item.value.datadouble;
        return std::isfinite(out)&&out>=0;
    };
    return get(t.gpuCurrentTemperature,CTL_UNITS_TEMPERATURE_CELSIUS,values[0]) &&
           get(t.timeStamp,CTL_UNITS_TIME_SECONDS,values[1]) &&
           get(t.globalActivityCounter,CTL_UNITS_TIME_SECONDS,values[2]);
}
