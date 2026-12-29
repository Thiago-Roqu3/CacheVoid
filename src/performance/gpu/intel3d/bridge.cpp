// Adapter-wide 3D features only. Keep Intel's C ABI in the SDK header.
#define NOMINMAX
#include <windows.h>
#include <new>
#include "../../../../vendor/igcl/igcl_api.h"

namespace {
struct Session {
    HMODULE dll = LoadLibraryExW(L"ControlLib.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    ctl_api_handle_t api{};
    ctl_device_adapter_handle_t gpu{};
    ctl_3d_feature_details_t features[64]{};
    uint32_t count{};
    template<class T> T proc(const char* name) {
        return dll ? reinterpret_cast<T>(GetProcAddress(dll, name)) : nullptr;
    }
    decltype(&ctlClose) close = proc<decltype(&ctlClose)>("ctlClose");
    decltype(&ctlGetSet3DFeature) access = proc<decltype(&ctlGetSet3DFeature)>("ctlGetSet3DFeature");
    ~Session() {
        if (api) close(api);
        if (dll) FreeLibrary(dll);
    }
    bool open(uint32_t index, uint32_t* total, ctl_device_adapter_properties_t& info) {
        auto init = proc<decltype(&ctlInit)>("ctlInit");
        auto list = proc<decltype(&ctlEnumerateDevices)>("ctlEnumerateDevices");
        auto props = proc<decltype(&ctlGetDeviceProperties)>("ctlGetDeviceProperties");
        auto caps = proc<decltype(&ctlGetSupported3DCapabilities)>("ctlGetSupported3DCapabilities");
        if (!init || !close || !list || !props || !caps || !access) return false;
        ctl_init_args_t args{};
        args.Size = sizeof(args);
        args.AppVersion = CTL_IMPL_VERSION;
        if (init(&args, &api) || !api) return false;
        ctl_device_adapter_handle_t devices[16]{};
        uint32_t n = 0;
        if (list(api, &n, nullptr) || n > 16) return false;
        *total = n;
        if (index >= n || list(api, &n, devices) || n > 16 || index >= n) return false;
        gpu = devices[index];
        LUID luid{};
        info.Size = sizeof(info);
        info.Version = 2; // PCI location and subsystem IDs survive a reboot.
        info.pDeviceID = &luid;
        info.device_id_size = sizeof(luid);
        if (!gpu || props(gpu, &info) || info.Version < 2 ||
            info.device_type != CTL_DEVICE_TYPE_GRAPHICS || info.pci_vendor_id != 0x8086 ||
            !info.driver_version || !info.pci_device_id ||
            !(info.supported_subfunction_flags & CTL_SUPPORTED_FUNCTIONS_FLAG_3D)) return false;
        ctl_3d_feature_caps_t data{};
        data.Size = sizeof(data);
        if (caps(gpu, &data) || !data.NumSupportedFeatures || data.NumSupportedFeatures > 64) return false;
        count = data.NumSupportedFeatures;
        data.pFeatureDetails = features;
        return !caps(gpu, &data) && data.NumSupportedFeatures == count;
    }
    const ctl_3d_feature_details_t* find(uint32_t id) const {
        switch (id) {
        case CTL_3D_FEATURE_FRAME_PACING:
        case CTL_3D_FEATURE_FRAME_LIMIT:
        case CTL_3D_FEATURE_ADAPTIVE_TESSELLATION:
        case CTL_3D_FEATURE_SHARPENING_FILTER:
        case CTL_3D_FEATURE_ANISOTROPIC:
        case CTL_3D_FEATURE_CMAA:
        case CTL_3D_FEATURE_TEXTURE_FILTERING_QUALITY:
        case CTL_3D_FEATURE_MSAA:
        case CTL_3D_FEATURE_LOW_LATENCY: break;
        default: return nullptr;
        }
        const bool numeric = id == CTL_3D_FEATURE_FRAME_LIMIT ||
            id == CTL_3D_FEATURE_ADAPTIVE_TESSELLATION || id == CTL_3D_FEATURE_SHARPENING_FILTER;
        auto type = numeric ? CTL_PROPERTY_VALUE_TYPE_INT32 : CTL_PROPERTY_VALUE_TYPE_ENUM;
        const ctl_3d_feature_details_t* match = nullptr;
        for (uint32_t i = 0; i < count; ++i) {
            if (uint32_t(features[i].FeatureType) != id) continue;
            if (match || features[i].ValueType != type) return nullptr;
            match = &features[i];
        }
        return match;
    }
};
struct Identity {
    uint64_t version;
    uint32_t device, subsystem, address, integrated;
    char name[100];
};
struct Cap {
    uint64_t options, conflicts;
    int32_t low, high, step, initial;
};
struct Value { int32_t number; uint32_t enabled; };
static_assert(sizeof(Identity)==128 && sizeof(Cap)==32 && sizeof(Value)==8, "FFI layout");
}

extern "C" void* tr3d_open(uint32_t index, uint32_t* total, Identity* out) {
    auto s = new(std::nothrow) Session;
    ctl_device_adapter_properties_t info{};
    if (!s || !s->open(index, total, info)) { delete s; return nullptr; }
    out->version = info.driver_version;
    out->device = info.pci_device_id;
    out->subsystem = uint32_t(info.pci_subsys_vendor_id) << 16 | info.pci_subsys_id;
    auto bdf = info.adapter_bdf;
    out->address = uint32_t(bdf.bus) << 16 | uint32_t(bdf.device) << 8 | bdf.function;
    out->integrated = (info.graphics_adapter_properties & CTL_ADAPTER_PROPERTIES_FLAG_INTEGRATED) != 0;
    static_assert(sizeof(info.name) == sizeof(out->name), "IGCL name");
    memcpy(out->name, info.name, sizeof(out->name));
    return s;
}
extern "C" void tr3d_close(Session* s) { delete s; }

// Optional read-only telemetry. An unavailable PCI query must not block 3D profiles.
extern "C" int tr3d_rebar(Session* s) {
    auto read = s->proc<decltype(&ctlPciGetProperties)>("ctlPciGetProperties");
    ctl_pci_properties_t pci{};
    pci.Size = sizeof(pci);
    if (!read || read(s->gpu, &pci) || !pci.resizable_bar_supported) return -1;
    return pci.resizable_bar_enabled ? 1 : 0;
}

extern "C" int tr3d_cap(Session* s, uint32_t id, Cap* cap) {
    auto f = s->find(id);
    if (!f) return 0;
    cap->conflicts = uint64_t(f->ConflictingFeatures);
    // Also honor asymmetric declarations from other features.
    for (uint32_t i = 0; i < s->count; ++i) {
        const auto& other = s->features[i];
        if (uint64_t(other.ConflictingFeatures) & (1ull << id)) {
            if (uint32_t(other.FeatureType) >= 64) return 0;
            cap->conflicts |= 1ull << other.FeatureType;
        }
    }
    if (f->ValueType == CTL_PROPERTY_VALUE_TYPE_ENUM) {
        cap->options = f->Value.EnumType.SupportedTypes;
    } else {
        const auto& r = f->Value.IntType.RangeInfo;
        cap->low = r.min_possible_value;
        cap->high = r.max_possible_value;
        cap->step = r.step_size;
        cap->initial = r.default_value;
    }
    return 1;
}
extern "C" int tr3d_access(Session* s, uint32_t id, int write, Value* value) {
    auto f = s->find(id);
    if (!f) return 0;
    ctl_3d_feature_getset_t q{};
    q.Size = sizeof(q);
    q.FeatureType = f->FeatureType;
    q.ValueType = f->ValueType;
    q.bSet = write != 0; // null ApplicationName selects the adapter's global profile
    if (write) {
        if (q.ValueType == CTL_PROPERTY_VALUE_TYPE_ENUM) {
            q.Value.EnumType.EnableType = uint32_t(value->number);
        } else {
            q.Value.IntType.Enable = value->enabled != 0;
            q.Value.IntType.Value = value->number;
        }
    }
    if (s->access(s->gpu, &q) || q.ValueType != f->ValueType || q.FeatureType != f->FeatureType) return 0;
    if (!write) {
        if (q.ValueType == CTL_PROPERTY_VALUE_TYPE_ENUM) {
            value->number = int32_t(q.Value.EnumType.EnableType);
            value->enabled = 1;
        } else {
            value->number = q.Value.IntType.Value;
            value->enabled = q.Value.IntType.Enable;
        }
    }
    return 1;
}
