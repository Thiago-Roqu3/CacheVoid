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
    if(vendor==0x8086 || vendor==0x1002) return desc.AdapterLuid.LowPart==bus && UINT(desc.AdapterLuid.HighPart)==slot;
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
    ComPtr<ID3D11Buffer> memory, localCopy, readback;
    UINT seed=0;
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
extern "C" int tr_load_check(void* ptr, UINT dispatches) {
    auto& l = *static_cast<Load*>(ptr);
    // Clear first so a skipped dispatch cannot pass with stale data.
    const UINT zero[4]{};
    l.context->ClearUnorderedAccessViewUint(l.view.Get(), zero);
    if (dispatches == 0 || dispatches > 12) return 0;
    for (UINT i=0; i<dispatches; ++i) l.context->Dispatch(elements / 128, 1, 1);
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
    IGCL(OverclockPowerLimitGetV2);
    IGCL(OverclockPowerLimitSetV2);
    IGCL(OverclockGpuMaxVoltageOffsetGetV2);
    IGCL(OverclockGpuMaxVoltageOffsetSetV2);
    IGCL(OverclockVramMemSpeedLimitGetV2);
    IGCL(OverclockVramMemSpeedLimitSetV2);
    IGCL(EnumFans);
    IGCL(FanGetProperties);
    IGCL(FanGetConfig);
    IGCL(FanGetState);
    IGCL(FanSetDefaultMode);
    IGCL(FanSetFixedSpeedMode);
    ctl_fan_handle_t fans[8]{};
    UINT fanCount=0;
    bool integrated=false;
    bool byteUnits=false;
    double baseSpeed=0,delta=0;
    bool configured=false;
#undef IGCL
    ~Intel(){ if(api) Close(api); }
    bool init(UINT index,ctl_device_adapter_properties_t& desc,LUID& luid,UINT* total){
        if(!Init || !Close || !EnumerateDevices || !GetDeviceProperties || !PowerTelemetryGet) return false;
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
    p->integrated=(desc.graphics_adapter_properties & CTL_ADAPTER_PROPERTIES_FLAG_INTEGRATED)!=0;
    id->lo=luid.LowPart;id->hi=UINT(luid.HighPart);
    memcpy(id->name,desc.name,100);
    return p;
}
extern "C" void tr_intel_close(Intel* p){delete p;}
extern "C" int tr_intel_read(Intel* p,int* current,int* ceiling){
    ctl_oc_properties_t props{};
    props.Size=sizeof(props);
    if(!p->OverclockGetProperties||!p->OverclockWaiverSet||!p->OverclockGpuFrequencyOffsetGetV2||!p->OverclockGpuFrequencyOffsetSetV2||p->OverclockGetProperties(p->device,&props)||!props.bSupported)return 0;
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


// A new 32 MiB address-dependent pattern on every check, outside the
// compute buffer. Compare all words after a GPU copy to staging memory.
extern "C" int tr_memory_check(void* ptr) {
    auto& l=*static_cast<Load*>(ptr);
    constexpr UINT bytes=32*1024*1024;
    if(!l.memory || !l.localCopy || !l.readback){
        l.memory.Reset();l.localCopy.Reset();l.readback.Reset();
        D3D11_BUFFER_DESC d{bytes,D3D11_USAGE_DYNAMIC,D3D11_BIND_VERTEX_BUFFER,D3D11_CPU_ACCESS_WRITE,0,0};
        if(FAILED(l.device->CreateBuffer(&d,nullptr,&l.memory)))return 0;
        d={bytes,D3D11_USAGE_DEFAULT,D3D11_BIND_SHADER_RESOURCE,0,0,0};
        if(FAILED(l.device->CreateBuffer(&d,nullptr,&l.localCopy)))return 0;
        d={bytes,D3D11_USAGE_STAGING,0,D3D11_CPU_ACCESS_READ,0,0};
        if(FAILED(l.device->CreateBuffer(&d,nullptr,&l.readback)))return 0;
    }
    D3D11_MAPPED_SUBRESOURCE map{};
    if(FAILED(l.context->Map(l.memory.Get(),0,D3D11_MAP_WRITE_DISCARD,0,&map)))return 0;
    l.seed+=0x9e3779b9u;
    for(UINT i=0;i<bytes/4;i++)static_cast<UINT*>(map.pData)[i]=(i*2654435761u)^l.seed;
    l.context->Unmap(l.memory.Get(),0);
    l.context->CopyResource(l.localCopy.Get(),l.memory.Get());
    l.context->CopyResource(l.readback.Get(),l.localCopy.Get());
    if(FAILED(l.context->Map(l.readback.Get(),0,D3D11_MAP_READ,0,&map)))return 0;
    bool ok=true;
    for(UINT i=0;i<bytes/4;i++){
        if(static_cast<const UINT*>(map.pData)[i]!=((i*2654435761u)^l.seed)){ok=false;break;}
    }
    l.context->Unmap(l.readback.Get(),0);
    return ok;
}

// Shared with the range tests. Stage numbers use the original 15-unit
// worker scale, never the raw voltage or memory-speed unit.
extern "C" int tr_stage(double base,double low,double high,double step,double delta,
                        double value,int* current,int* ceiling){
    if(!std::isfinite(base)||!std::isfinite(low)||!std::isfinite(high)||
       !std::isfinite(step)||!std::isfinite(delta)||!std::isfinite(value)||
       step<=0||delta==0||low>base||base>high)return 0;
    const double steps=fabs(delta)/step;
    const double stage=(value-base)/delta;
    if(!(steps>=1 && steps<=100000 && fabs(steps-round(steps))<1e-6) ||
       !(stage>=-1e-6 && stage<=4.000001 && fabs(stage-round(stage))<1e-6))return 0;
    *current=int(round(stage))*15;
    *ceiling=0;
    for(int i=1;i<=4;i++){
        const double val=base+delta*i;
        if(val<low || val>high)break;
        *ceiling=i*15;
    }
    if(!*ceiling||*current>*ceiling)return 0;
    return 1;
}

// The worker counts validated stages. Convert to driver units only here.
// Voltage is always zero or negative. VRAM speed is absolute, not an offset.
extern "C" int tr_intel_extra(Intel* p,int mode,int* current,int* ceiling){
    ctl_oc_properties_t props{};
    props.Size=sizeof(props);
    props.Version=1;
    if(!p->OverclockGetProperties || !p->OverclockWaiverSet ||
        p->OverclockGetProperties(p->device,&props) || !props.bSupported)return 0;
    const bool mem=mode==1;
    auto& c=mem?props.vramMemSpeedLimit:props.gpuVoltageOffset;
    if(!c.bSupported || !std::isfinite(c.Default) || !std::isfinite(c.min) ||
       !std::isfinite(c.max) || !(c.step>0) || c.min>c.Default || c.Default>c.max)return 0;
    double value=0,delta=0;
    if(mem){
        if(p->integrated || c.bRelative || c.Default<=0 || !p->OverclockVramMemSpeedLimitGetV2 ||
           !p->OverclockVramMemSpeedLimitSetV2 || p->OverclockVramMemSpeedLimitGetV2(p->device,&value))return 0;
        if(c.units==CTL_UNITS_OPERATIONS_MTS)delta=50.;
        else if(c.units==CTL_UNITS_OPERATIONS_GTS || c.units==CTL_UNITS_MEM_SPEED_GBPS)delta=0.05;
        else return 0;
    }else{
        if(mode!=2 || c.Default!=0 || !p->OverclockGpuMaxVoltageOffsetGetV2 ||
           !p->OverclockGpuMaxVoltageOffsetSetV2 || p->OverclockGpuMaxVoltageOffsetGetV2(p->device,&value))return 0;
        if(c.units==CTL_UNITS_VOLTAGE_MILLIVOLTS)delta=-5.;
        else if(c.units==CTL_UNITS_VOLTAGE_VOLTS)delta=-0.005;
        else return 0;
    }
    if(!tr_stage(c.Default,c.min,c.max,c.step,delta,value,current,ceiling))return 0;
    bool bytes=c.units==CTL_UNITS_MEM_SPEED_GBPS;
    if(p->configured && (p->baseSpeed!=c.Default || p->delta!=delta || p->byteUnits!=bytes))return 0;
    p->byteUnits=bytes;
    p->baseSpeed=c.Default;
    p->delta=delta;
    return 1;
}
extern "C" int tr_intel_bytes(Intel* p){return p->byteUnits;}
extern "C" int tr_intel_prepare(Intel* p,int mode){
    int current=0,cap=0;
    if(!tr_intel_extra(p,mode,&current,&cap)||current)return 0;
    p->configured=true;
    return tr_intel_extra(p,mode,&current,&cap)&&current==0;
}
extern "C" int tr_intel_adjust(Intel* p,int mode,int stage){
    if(!p->configured || stage<0 || stage>60 || stage%15)return 0;
    const double value=p->baseSpeed+(stage/15)*p->delta;
    if(mode==2 && value<=0)return !p->OverclockGpuMaxVoltageOffsetSetV2(p->device,value);
    if(mode!=1 || p->delta<=0)return 0;
    auto r=p->OverclockVramMemSpeedLimitSetV2(p->device,value);
    if(r==CTL_RESULT_ERROR_RESET_DEVICE_REQUIRED || r==CTL_RESULT_ERROR_FULL_REBOOT_REQUIRED){
        if(stage)p->OverclockVramMemSpeedLimitSetV2(p->device,p->baseSpeed);
        return -1;
    }
    return !r;
}
extern "C" UINT tr_intel_fans(Intel* p){
    if(!p->EnumFans||!p->FanGetProperties||!p->FanGetConfig||!p->FanGetState||
       !p->FanSetDefaultMode||!p->FanSetFixedSpeedMode)return 0;
    UINT count=0;
    if(p->EnumFans(p->device,&count,nullptr)||!count||count>8||
       p->EnumFans(p->device,&count,p->fans)||count>8)return 0;
    for(UINT i=0;i<count;i++){
        ctl_fan_properties_t props{};
        props.Size=sizeof(props);
        if(p->FanGetProperties(p->fans[i],&props)||!props.canControl||
           !(props.supportedModes&(1u<<CTL_FAN_SPEED_MODE_FIXED))||
           !(props.supportedUnits&(1u<<CTL_FAN_SPEED_UNITS_PERCENT)))return 0;
    }
    return p->fanCount=count;
}
extern "C" int tr_intel_policy(Intel* p,UINT i,int* speed){
    ctl_fan_config_t c{};
    c.Size=sizeof(c);
    if(i>=p->fanCount||p->FanGetConfig(p->fans[i],&c))return 0;
    if(c.mode==CTL_FAN_SPEED_MODE_DEFAULT){
        if(p->FanGetState(p->fans[i],CTL_FAN_SPEED_UNITS_PERCENT,speed)||*speed<0)return 0;
        return 1;
    }
    if(c.mode!=CTL_FAN_SPEED_MODE_FIXED||c.speedFixed.units!=CTL_FAN_SPEED_UNITS_PERCENT)return 0;
    *speed=c.speedFixed.speed;
    return 2;
}
extern "C" int tr_intel_fan_set(Intel* p,UINT i,UINT speed){
    if(i>=p->fanCount)return 0;
    if(!speed)return !p->FanSetDefaultMode(p->fans[i]);
    ctl_fan_speed_t c{};
    c.Size=sizeof(c);c.units=CTL_FAN_SPEED_UNITS_PERCENT;c.speed=int(speed);
    return speed>=75 && speed<=100 && !p->FanSetFixedSpeedMode(p->fans[i],&c);
}

// Adapter-scoped sustained GPU limit only. Do not enumerate package
// power domains, change CPU limits, averaging windows, PL2 or PL4.
namespace {
bool intelPower(Intel* p,ctl_oc_properties_t& props,double& scale){
    if(!p->OverclockGetProperties || !p->OverclockPowerLimitGetV2 ||
       !p->OverclockPowerLimitSetV2 || !p->OverclockWaiverSet)return false;
    props.Size=sizeof(props);
    props.Version=1;
    if(p->OverclockGetProperties(p->device,&props))return false;
    auto& c=props.powerLimit;
    if(!props.bSupported || !c.bSupported || c.bRelative)return false;
    if(c.units==CTL_UNITS_POWER_WATTS)scale=1000.;
    else if(c.units==CTL_UNITS_POWER_MILLIWATTS)scale=1.;
    else return false;
    return true;
}
bool asMilliwatts(double v,double scale,UINT& out){
    double mw=v*scale;
    if(!std::isfinite(mw)||mw<0||mw>2000000||fabs(mw-round(mw))>1e-5)return false;
    out=UINT(round(mw));
    return true;
}
}
extern "C" int tr_intel_power_read(Intel* p,UINT* out){
    ctl_oc_properties_t props{};
    double scale=0,current=0;
    if(!intelPower(p,props,scale) || p->OverclockPowerLimitGetV2(p->device,&current))return 0;
    auto& c=props.powerLimit;
    return asMilliwatts(c.min,scale,out[0]) && asMilliwatts(c.Default,scale,out[1]) &&
           asMilliwatts(c.max,scale,out[2]) && asMilliwatts(c.step,scale,out[3]) &&
           asMilliwatts(current,scale,out[4]) && out[3]>0 && out[4]>0;
}
extern "C" int tr_intel_power_set(Intel* p,UINT mw){
    ctl_oc_properties_t props{};
    double scale=0;
    if(!intelPower(p,props,scale))return 0;
    auto& c=props.powerLimit;
    const double value=mw/scale;
    if(!mw || !(c.step>0 && c.min<=value && value<=c.Default && c.Default<=c.max &&
                 value>=0.8*c.Default-1e-8))return 0;
    double steps=(c.Default-value)/c.step;
    if(!std::isfinite(steps)||fabs(steps-round(steps))>1e-5)return 0;
    return !p->OverclockPowerLimitSetV2(p->device,value);
}
extern "C" int tr_intel_stock_offsets(Intel* p,int combined){
    ctl_oc_properties_t props{};
    double scale=0;
    if(!intelPower(p,props,scale))return 0;
    auto stock=[&](const ctl_oc_control_info_t& info,decltype(p->OverclockPowerLimitGetV2) read){
        if(!info.bSupported)return true;
        double value=0;
        return read && !read(p->device,&value) && std::isfinite(value) &&
               fabs(value-info.Default)<1e-6;
    };
    if(combined)return stock(props.gpuVoltageOffset,p->OverclockGpuMaxVoltageOffsetGetV2);
    return stock(props.gpuFrequencyOffset,p->OverclockGpuFrequencyOffsetGetV2) &&
           stock(props.gpuVoltageOffset,p->OverclockGpuMaxVoltageOffsetGetV2) &&
           stock(props.vramMemSpeedLimit,p->OverclockVramMemSpeedLimitGetV2);
}
extern "C" int tr_intel_energy(Intel* p,double* out){
    ctl_power_telemetry_t t{};
    t.Size=sizeof(t);
    if(p->PowerTelemetryGet(p->device,&t))return 0;
    auto get=[](const ctl_oc_telemetry_item_t& item,ctl_units_t units,double& v){
        if(!item.bSupported || item.type!=CTL_DATA_TYPE_DOUBLE || item.units!=units)return false;
        v=item.value.datadouble;
        return std::isfinite(v)&&v>=0;
    };
    return get(t.timeStamp,CTL_UNITS_TIME_SECONDS,out[0]) &&
           get(t.globalActivityCounter,CTL_UNITS_TIME_SECONDS,out[1]) &&
           get(t.gpuEnergyCounter,CTL_UNITS_ENERGY_JOULES,out[2]);
}

// LUIDs change after reboot. Bind saved settings to the adapter's PnP
// instance and driver version, using the same DXGI match as the workload.
extern "C" int tr_profile_device(UINT bus,UINT slot,UINT vendor,WCHAR* key,UINT64* version){
    Module dxgi{L"dxgi.dll"};
    auto create=dxgi.get<decltype(&CreateDXGIFactory1)>("CreateDXGIFactory1");
    ComPtr<IDXGIFactory1> factory;
    if(!create || FAILED(create(IID_PPV_ARGS(&factory))))return 0;
    for(UINT i=0;;i++){
        ComPtr<IDXGIAdapter1> adapter;
        if(FAILED(factory->EnumAdapters1(i,&adapter)))return 0;
        if(!matches(adapter.Get(),bus,slot,vendor))continue;
        DXGI_ADAPTER_DESC1 desc{};
        if(FAILED(adapter->GetDesc1(&desc)))return 0;
        D3DKMT_OPENADAPTERFROMLUID open{};
        open.AdapterLuid=desc.AdapterLuid;
        if(D3DKMTOpenAdapterFromLuid(&open))return 0;
        UINT len=1024;
        D3DKMT_QUERY_PHYSICAL_ADAPTER_PNP_KEY pnp{0,D3DKMT_PNP_KEY_HARDWARE,key,&len};
        D3DKMT_QUERYADAPTERINFO q{open.hAdapter,KMTQAITYPE_PHYSICALADAPTERPNPKEY,&pnp,sizeof(pnp)};
        auto status=D3DKMTQueryAdapterInfo(&q);
        D3DKMT_KMD_DRIVER_VERSION ver{};
        D3DKMT_QUERYADAPTERINFO v{open.hAdapter,KMTQAITYPE_KMD_DRIVER_VERSION,&ver,sizeof(ver)};
        auto result=D3DKMTQueryAdapterInfo(&v);
        D3DKMT_CLOSEADAPTER close{open.hAdapter};
        D3DKMTCloseAdapter(&close);
        if(result || !ver.DriverVersion.QuadPart)return 0;
        *version=UINT64(ver.DriverVersion.QuadPart);
        // GeForce has a stable NVML device UUID independent of PnP paths.
        return vendor==0x10de || (!status && len<=1024 && key[0]);
    }
}
