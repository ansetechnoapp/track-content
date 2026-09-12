#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <cstdint>
#include <cstring>
#include <fstream>
#include <filesystem>
#include <functional>
#include <iostream>
#include <memory>
#include <iomanip>
#include <new>
#include <sstream>
#include <string>
#include <atomic>
#include <thread>
#include <unordered_set>
#include <vector>

namespace {

using OpaqueShared = std::shared_ptr<void>;

LONG CALLBACK probe_exception_handler(EXCEPTION_POINTERS* pointers) {
  if (!pointers || !pointers->ExceptionRecord || !pointers->ContextRecord) {
    return EXCEPTION_CONTINUE_SEARCH;
  }
  const auto code = pointers->ExceptionRecord->ExceptionCode;
  if (code == EXCEPTION_ACCESS_VIOLATION || code == EXCEPTION_STACK_OVERFLOW ||
      code == STATUS_STACK_BUFFER_OVERRUN) {
    std::cerr << "NATIVE_EXCEPTION code=0x" << std::hex << code
              << " address=" << pointers->ExceptionRecord->ExceptionAddress
              << " rip=0x" << pointers->ContextRecord->Rip;
    if (pointers->ExceptionRecord->NumberParameters >= 2) {
      std::cerr << " fault=0x" << pointers->ExceptionRecord->ExceptionInformation[1];
    }
    std::cerr << " rax=0x" << pointers->ContextRecord->Rax
              << " rbx=0x" << pointers->ContextRecord->Rbx
              << " rcx=0x" << pointers->ContextRecord->Rcx
              << " rdx=0x" << pointers->ContextRecord->Rdx
              << " r8=0x" << pointers->ContextRecord->R8
              << " r9=0x" << pointers->ContextRecord->R9
              << std::dec << '\n';
  }
  return EXCEPTION_CONTINUE_SEARCH;
}

constexpr const char* kGetDraftFromJson =
    "?GetDraftFromJson@lvve@@YA?AV?$shared_ptr@VDraft@lvve@@@std@@AEBV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@3@@Z";
constexpr const char* kCreateVeUtils =
    "?CreateVEUtils@VESDKModule@lvve@@SA?AV?$shared_ptr@VIVEUtils@vesdk@@@std@@XZ";
constexpr const char* kCreateVeEditorPc =
    "?createVEEditorPc@VESDKModule@internal@wrapper@lyra@@SA?AV?$shared_ptr@VIVEEditor@vesdk@@@std@@XZ";
constexpr const char* kNewVeWrapperCtor =
    "??0NewVEWrapper@lvve@@QEAA@PEAXPEBUVEAdapterConfig@adapter@1@J@Z";
constexpr const char* kNewVeWrapperDtor = "??1NewVEWrapper@lvve@@UEAA@XZ";
constexpr const char* kNewVeWrapperInit = "?init@NewVEWrapper@lvve@@QEAAXXZ";
constexpr const char* kNewVeWrapperEditor = "?editor@NewVEWrapper@lvve@@QEAA?AV?$shared_ptr@VIVEEditor@vesdk@@@std@@XZ";
constexpr const char* kNewVeWrapperPrepare = "?prepare@NewVEWrapper@lvve@@QEAA_NXZ";
constexpr const char* kNewVeWrapperCreateSubSeq = "?createSubSeq@NewVEWrapper@lvve@@QEAA?AV?$shared_ptr@VIVESequence@vesdk@@@std@@XZ";
constexpr const char* kNewVeWrapperCurEditSeq = "?curEditSeq@NewVEWrapper@lvve@@QEAA?AV?$shared_ptr@VIVESequence@vesdk@@@std@@XZ";
constexpr const char* kNewVeWrapperSetCurEditSeq = "?setCurEditSeq@NewVEWrapper@lvve@@QEAAXV?$shared_ptr@VIVESequence@vesdk@@@std@@_N@Z";
constexpr const char* kCloneSubSequence = "?preCompileOptimizeCloneSubSequence@CombinationUtils@lvve@@SA?AV?$shared_ptr@VIVESequence@vesdk@@@std@@JJAEBV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@4@@Z";
constexpr const char* kVeWrapperCtor =
    "??0VeWrapper@wrapper@lyra@@QEAA@J@Z";
constexpr const char* kVeWrapperDtor =
    "??1VeWrapper@wrapper@lyra@@QEAA@XZ";
constexpr const char* kVeWrapperInit =
    "?init@VeWrapper@wrapper@lyra@@QEAA_NPEBUVEAdapterConfig@adapter@lvve@@@Z";
constexpr const char* kVeWrapperInitWithName =
    "?init@VeWrapper@wrapper@lyra@@QEAA_NPEBUVEAdapterConfig@adapter@lvve@@AEBV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@@Z";
constexpr const char* kVeWrapperInitVeConfig =
    "?initVeConfig@VeWrapper@wrapper@lyra@@SAXPEBUVEAdapterConfig@adapter@lvve@@@Z";
constexpr const char* kVeWrapperGetConfig =
    "?getVeAdapterConfig@VeWrapper@wrapper@lyra@@QEAA?AV?$shared_ptr@UVEAdapterConfig@adapter@lvve@@@std@@XZ";
constexpr const char* kVeWrapperGetContext =
    "?getVeContext@VeWrapper@wrapper@lyra@@QEBA?AV?$shared_ptr@UVeContext@internal@wrapper@lyra@@@std@@XZ";
constexpr const char* kSessionCtor =
    "??0Session@lyra@@QEAA@AEBV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@@Z";
constexpr const char* kSessionDtor = "??1Session@lyra@@QEAA@XZ";
constexpr const char* kSessionOpen =
    "?open@Session@lyra@@QEAAXJPEBUVEAdapterConfig@adapter@lvve@@AEBV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@@Z";
constexpr const char* kSessionClose = "?close@Session@lyra@@QEAAXXZ";
constexpr const char* kSessionDraftTransaction =
    "?draftTransaction@Session@lyra@@QEAA?AV?$shared_ptr@VDraft@lvve@@@std@@AEBV?$function@$$A6AXV?$shared_ptr@VDraft@lvve@@@std@@@Z@4@J@Z";
constexpr const char* kDraftCopyAssign = "??4Draft@lvve@@QEAAAEAV01@AEBV01@@Z";
constexpr const char* kGetJsonStrFromDraft =
    "?GetJsonStrFromDraft@lvve@@YA_NAEBV?$shared_ptr@VDraft@lvve@@@std@@AEAV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@3@@Z";
constexpr const char* kServerInstance = "?instance@Server@lyra@@SAPEAU12@XZ";
constexpr const char* kServerStartup = "?startup@Server@lyra@@QEAAXPEBUVEGlobalConfig@lvve@@@Z";
constexpr const char* kVeGlobalConfigInit =
    "?veGlobalConfigInit@VESDKModule@internal@wrapper@lyra@@SAXPEBUVEAdapterConfig@adapter@lvve@@@Z";
constexpr const char* kVeAbConfigInit =
    "?veAbConfigInit@VESDKModule@internal@wrapper@lyra@@SAXPEBUVEAdapterConfig@adapter@lvve@@@Z";
constexpr const char* kInitVeAbConfig = "?InitVEAbConfig@lvve@@YAXPEBUVEAdapterConfig@adapter@1@@Z";
constexpr const char* kServerOpenSession =
    "?openSession@Server@lyra@@QEAAJPEBUVEAdapterConfig@adapter@lvve@@AEBV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@1@Z";
constexpr const char* kServerOpenSessionOne =
    "?openSession@Server@lyra@@QEAAJPEBUVEAdapterConfig@adapter@lvve@@AEBV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@@Z";
constexpr const char* kServerGetSession =
    "?getSession@Server@lyra@@QEAA?AV?$shared_ptr@USession@lyra@@@std@@J@Z";
constexpr const char* kServerShutdown = "?shutdown@Server@lyra@@QEAAXXZ";
constexpr const char* kServerPumpOnce = "?pumpOnce@Server@lyra@@QEAA_NXZ";
constexpr const char* kServerDraftTransaction =
    "?draftTransaction@Server@lyra@@QEAA?AV?$shared_ptr@VDraft@lvve@@@std@@JAEBV?$function@$$A6AXV?$shared_ptr@VDraft@lvve@@@std@@@Z@4@J@Z";
constexpr const char* kSessionGetVeWrapper =
    "?getVeWrapper@Session@lyra@@QEAA?AV?$shared_ptr@UVeWrapper@wrapper@lyra@@@std@@XZ";
constexpr const char* kSessionInitVeWrapper =
    "?initVeWrapper@Session@lyra@@QEAA_NPEBUVEAdapterConfig@adapter@lvve@@@Z";
constexpr const char* kSessionDoInitVeWrapper =
    "?doInitVeWrapper@Session@lyra@@AEAA?AU?$pair@V?$shared_ptr@UVeWrapper@wrapper@lyra@@@std@@_N@std@@PEBUVEAdapterConfig@adapter@lvve@@@Z";
constexpr const char* kVeWrapperFocusedTimelineEditorId =
    "?focusedTimelineEditorId@VeWrapper@wrapper@lyra@@QEAAJXZ";
constexpr const char* kVeWrapperTimelineEditor =
    "?timelineEditor@VeWrapper@wrapper@lyra@@QEAA?AV?$shared_ptr@VVeTimelineEditor@wrapper@lyra@@@std@@J@Z";
constexpr const char* kLyraCliCreateInt =
    "?Create@Client@lyra_cli@@SA?AV?$shared_ptr@VClient@lyra_cli@@@std@@J@Z";
constexpr const char* kLyraCliCreateOptions =
    "?Create@Client@lyra_cli@@SA?AV?$shared_ptr@VClient@lyra_cli@@@std@@AEBUCreateOptions@12@@Z";
constexpr const char* kDraftExportCreate = "?create@IDraftExport@lvve@@SAPEAV12@XZ";
constexpr const char* kDraftStoreManagerCtor =
    "??0DraftStoreManager@draft_store@@QEAA@AEBV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@0_N01@Z";
constexpr const char* kDraftStoreManagerDtor = "??1DraftStoreManager@draft_store@@UEAA@XZ";
constexpr const char* kDraftStoreFindFromPath =
    "?findDraftStoreFromPath@DraftStoreManager@draft_store@@AEAA?AV?$vector@V?$shared_ptr@VStoreWrapper@draft_store@@@std@@V?$allocator@V?$shared_ptr@VStoreWrapper@draft_store@@@std@@@2@@std@@AEBV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@@Z";
constexpr const char* kStoreWrapperDtor = "??1StoreWrapper@draft_store@@QEAA@XZ";
constexpr const char* kStoreWrapperOpen = "?open@StoreWrapper@draft_store@@QEAA_NXZ";
constexpr const char* kStoreWrapperDraftJsonFile =
    "?getDraftJsonFile@StoreWrapper@draft_store@@QEBA?AV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@XZ";
constexpr const char* kStoreWrapperReadDraftJson =
    "?readDraftJson@StoreWrapper@draft_store@@QEAA?AUReadDraftJsonResult@2@XZ";

std::size_t module_size(HMODULE module) {
  const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(module);
  if (!dos || dos->e_magic != IMAGE_DOS_SIGNATURE) return 0;
  const auto* nt = reinterpret_cast<const IMAGE_NT_HEADERS*>(
      reinterpret_cast<const unsigned char*>(module) + dos->e_lfanew);
  if (nt->Signature != IMAGE_NT_SIGNATURE) return 0;
  return nt->OptionalHeader.SizeOfImage;
}

bool readable_pointer(const void* pointer, std::size_t bytes = sizeof(void*)) {
  if (!pointer) return false;
  MEMORY_BASIC_INFORMATION info{};
  if (!VirtualQuery(pointer, &info, sizeof(info))) return false;
  if (info.State != MEM_COMMIT || (info.Protect & (PAGE_GUARD | PAGE_NOACCESS))) return false;
  const auto start = reinterpret_cast<std::uintptr_t>(pointer);
  const auto end = reinterpret_cast<std::uintptr_t>(info.BaseAddress) + info.RegionSize;
  return start <= end && bytes <= end - start;
}

void inspect_object(const char* label, const void* object, HMODULE module, std::size_t bytes) {
  const auto module_begin = reinterpret_cast<std::uintptr_t>(module);
  const auto module_end = module_begin + module_size(module);
  const auto* raw = reinterpret_cast<const unsigned char*>(object);
  std::cout << "OBJECT " << label << " address=" << object << " bytes=" << bytes << '\n';
  for (std::size_t offset = 0; offset + sizeof(void*) <= bytes; offset += sizeof(void*)) {
    if (!readable_pointer(raw + offset)) break;
    std::uintptr_t value{};
    std::memcpy(&value, raw + offset, sizeof(value));
    if (value >= module_begin && value < module_end) {
      std::cout << "FIELD " << label << " +0x" << std::hex << offset
                << " module_rva=0x" << (value - module_begin) << std::dec << '\n';
      continue;
    }
    const auto* pointed = reinterpret_cast<const void*>(value);
    if (!readable_pointer(pointed)) continue;
    std::uintptr_t first{};
    std::memcpy(&first, pointed, sizeof(first));
    if (first >= module_begin && first < module_end) {
      std::cout << "FIELD " << label << " +0x" << std::hex << offset
                << " object=" << pointed << " vtable_rva=0x" << (first - module_begin)
                << std::dec << '\n';
    }
  }
}

void dump_qwords(const char* label, const void* object, std::size_t bytes) {
  if (!object || !readable_pointer(object, bytes)) return;
  const auto* raw = reinterpret_cast<const unsigned char*>(object);
  std::cout << "QWORDS " << label << " address=" << object << " bytes=" << bytes << '\n';
  for (std::size_t offset = 0; offset + sizeof(std::uint64_t) <= bytes; offset += sizeof(std::uint64_t)) {
    std::uint64_t value{};
    std::memcpy(&value, raw + offset, sizeof(value));
    if (value) {
      std::cout << "QWORD " << label << " +0x" << std::hex << offset << "=0x" << value << std::dec << '\n';
    }
  }
}

void find_vtable_graph(const char* label, const void* root, HMODULE module,
                       std::size_t object_bytes, int depth,
                       std::unordered_set<std::uintptr_t>& visited) {
  if (!root || depth < 0) return;
  const auto address = reinterpret_cast<std::uintptr_t>(root);
  if (!visited.insert(address).second) return;
  const auto module_begin = reinterpret_cast<std::uintptr_t>(module);
  const auto module_end = module_begin + module_size(module);
  const auto* raw = reinterpret_cast<const unsigned char*>(root);
  for (std::size_t offset = 0; offset + sizeof(void*) <= object_bytes; offset += sizeof(void*)) {
    if (!readable_pointer(raw + offset)) break;
    std::uintptr_t value{};
    std::memcpy(&value, raw + offset, sizeof(value));
    if ((value >= module_begin && value < module_end) ||
        !readable_pointer(reinterpret_cast<const void*>(value))) continue;
    std::uintptr_t first{};
    std::memcpy(&first, reinterpret_cast<const void*>(value), sizeof(first));
    if (first < module_begin || first >= module_end) continue;
    const auto vtable_rva = first - module_begin;
    std::cout << "GRAPH " << label << " depth=" << depth << " +0x" << std::hex << offset
              << " object=" << reinterpret_cast<const void*>(value)
              << " vtable_rva=0x" << vtable_rva << std::dec << '\n';
    if (vtable_rva == 0x30f21c0 || vtable_rva == 0x30f21e8) {
      std::cout << "NEW_VE_WRAPPER_CANDIDATE object=" << reinterpret_cast<const void*>(value)
                << " vtable_rva=0x" << std::hex << vtable_rva << std::dec << '\n';
    }
    find_vtable_graph(label, reinterpret_cast<const void*>(value), module,
                      object_bytes > 0x400 ? 0x400 : object_bytes, depth - 1, visited);
  }
}

void dump_vtable(const char* label, const void* object, HMODULE module, std::size_t count) {
  if (!object || !readable_pointer(object)) return;
  std::uintptr_t table{};
  std::memcpy(&table, object, sizeof(table));
  const auto module_begin = reinterpret_cast<std::uintptr_t>(module);
  const auto module_end = module_begin + module_size(module);
  if (table < module_begin || table >= module_end ||
      !readable_pointer(reinterpret_cast<const void*>(table), count * sizeof(void*))) return;
  std::cout << "VTABLE " << label << " address=" << reinterpret_cast<const void*>(table) << '\n';
  for (std::size_t i = 0; i < count; ++i) {
    std::uintptr_t entry{};
    std::memcpy(&entry, reinterpret_cast<const unsigned char*>(table) + i * sizeof(void*), sizeof(entry));
    if (entry >= module_begin && entry < module_end) {
      std::cout << "VTABLE_ENTRY " << label << " [" << i << "] rva=0x" << std::hex
                << (entry - module_begin) << std::dec << '\n';
    }
  }
}

// DraftService requests are type-erased shared objects in the native SDK.
// This is the exact small control-block/object shape emitted by
// Session::draftTransaction (the object begins at control+0x10).
struct NativeSharedPair {
  void* object{};
  void* control{};
};

using NativeModuleAlloc = void*(__fastcall*)(std::size_t);
using NativeDraftRoute = void(__fastcall*)(void*, OpaqueShared*, const NativeSharedPair*, long);

OpaqueShared invoke_draft_service(HMODULE module, void* service,
                                  const std::string& method, long mode) {
  const auto module_base = reinterpret_cast<std::uintptr_t>(module);
  auto allocate = reinterpret_cast<NativeModuleAlloc>(module_base + 0x2D8393C);
  auto* control = reinterpret_cast<unsigned char*>(allocate(0x130));
  if (!control) return {};
  std::memset(control, 0, 0x130);
  *reinterpret_cast<std::uintptr_t*>(control) = module_base + 0x315DE68;
  *reinterpret_cast<std::uint32_t*>(control + 0x08) = 1;
  *reinterpret_cast<std::uint32_t*>(control + 0x0C) = 1;
  auto* object = control + 0x10;
  *reinterpret_cast<std::uintptr_t*>(object) = module_base + 0x315D8F8;
  new (object + 0x08) std::string("DraftService");
  new (object + 0x28) std::string(method);
  *reinterpret_cast<std::uint8_t*>(object + 0x4C) = 1;
  *reinterpret_cast<long*>(object + 0x48) = mode;
  using DraftCallback = std::function<void(OpaqueShared)>;
  new (control + 0xF0) DraftCallback([](OpaqueShared) {});
  *reinterpret_cast<std::uintptr_t*>(object + 0x118) = 0;
  NativeSharedPair request{object, control};
  OpaqueShared response;
  std::uintptr_t service_table{};
  if (readable_pointer(service)) {
    std::memcpy(&service_table, service, sizeof(service_table));
  }
  std::uintptr_t entry{};
  if (readable_pointer(reinterpret_cast<const void*>(service_table), 6 * sizeof(void*))) {
    std::memcpy(&entry, reinterpret_cast<const unsigned char*>(service_table) + 5 * sizeof(void*), sizeof(entry));
  }
  if (!entry) return {};
  reinterpret_cast<NativeDraftRoute>(entry)(service, &response, &request, mode);
  return response;
}

std::string read_file(const wchar_t* path) {
  std::ifstream stream(path, std::ios::binary);
  if (!stream) return {};
  std::ostringstream output;
  output << stream.rdbuf();
  return output.str();
}

template <typename Function>
Function require_symbol(HMODULE module, const char* name) {
  auto address = GetProcAddress(module, name);
  if (!address) {
    std::cerr << "SYMBOL_MISSING name=" << name << " win32=" << GetLastError() << '\n';
    return nullptr;
  }
  return reinterpret_cast<Function>(address);
}

template <typename Function>
Function require_symbol_fragment(HMODULE module, const char* fragment) {
  const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(module);
  if (!dos || dos->e_magic != IMAGE_DOS_SIGNATURE) return nullptr;
  const auto* nt = reinterpret_cast<const IMAGE_NT_HEADERS*>(
      reinterpret_cast<const unsigned char*>(module) + dos->e_lfanew);
  if (nt->Signature != IMAGE_NT_SIGNATURE) return nullptr;
  const auto& directory = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
  if (!directory.VirtualAddress || !directory.Size) return nullptr;
  const auto* exports = reinterpret_cast<const IMAGE_EXPORT_DIRECTORY*>(
      reinterpret_cast<const unsigned char*>(module) + directory.VirtualAddress);
  const auto* names = reinterpret_cast<const DWORD*>(
      reinterpret_cast<const unsigned char*>(module) + exports->AddressOfNames);
  const auto* ordinals = reinterpret_cast<const WORD*>(
      reinterpret_cast<const unsigned char*>(module) + exports->AddressOfNameOrdinals);
  const auto* functions = reinterpret_cast<const DWORD*>(
      reinterpret_cast<const unsigned char*>(module) + exports->AddressOfFunctions);
  for (DWORD index = 0; index < exports->NumberOfNames; ++index) {
    const char* name = reinterpret_cast<const char*>(
        reinterpret_cast<const unsigned char*>(module) + names[index]);
    if (!name || std::string(name).find(fragment) == std::string::npos) continue;
    const auto ordinal = ordinals[index];
    if (ordinal >= exports->NumberOfFunctions) continue;
    std::cout << "SYMBOL_FRAGMENT name=" << name << '\n';
    return reinterpret_cast<Function>(reinterpret_cast<unsigned char*>(module) + functions[ordinal]);
  }
  std::cerr << "SYMBOL_FRAGMENT_MISSING fragment=" << fragment << '\n';
  return nullptr;
}

}  // namespace

int wmain(int argc, wchar_t** argv) {
  std::cout << std::unitbuf;
  std::cerr << std::unitbuf;
  AddVectoredExceptionHandler(1, probe_exception_handler);
  if (argc < 4) {
    std::cerr << "usage: capcut-native-probe <app-dir> <draft-json> <parse|utils|editor|draft-store-inspect|newwrapper-direct|newwrapper-from-path|vewrapper-null|vewrapper-path|session-draft|session-inspect|session-load|session-router-init|session-init-wrapper|session-service|session-open-one|session-open-direct>\n";
    return 64;
  }

  const std::wstring app_dir = argv[1];
  const std::wstring dll_path = app_dir + L"\\videoeditor.dll";
  SetDllDirectoryW(app_dir.c_str());
  SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_USER_DIRS);
  AddDllDirectory(app_dir.c_str());

  HMODULE module = LoadLibraryExW(
      dll_path.c_str(), nullptr,
      LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_USER_DIRS);
  if (!module) {
    std::cerr << "DLL_LOAD_FAILED win32=" << GetLastError() << '\n';
    return 65;
  }
  std::cout << "DLL_LOADED\n";

  const std::wstring mode = argv[3];
  if (mode == L"lyra-cli-inspect") {
    const std::wstring cliPath = app_dir + L"\\lyra_cli_client.dll";
    HMODULE cliModule = LoadLibraryExW(
        cliPath.c_str(), nullptr,
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_USER_DIRS);
    if (!cliModule) {
      std::cerr << "LYRA_CLI_DLL_LOAD_FAILED win32=" << GetLastError() << '\n';
      return 90;
    }
    using CreateInt = OpaqueShared(__cdecl*)(long);
    using CreateOptions = void(__cdecl*)(OpaqueShared*, const void*);
    auto create = require_symbol<CreateInt>(cliModule, kLyraCliCreateInt);
    auto createOptions = require_symbol<CreateOptions>(cliModule, kLyraCliCreateOptions);
    std::cout << "LYRA_CLI_CREATE_SYMBOL ok=" << (create ? "true" : "false")
              << " options=" << (createOptions ? "true" : "false") << '\n';
    if (!create) return 91;
    const long kind = argc > 4 ? std::stol(std::filesystem::path(argv[4]).string()) : 0;
    OpaqueShared client;
    const std::string optionValue = argc > 5 ? std::filesystem::path(argv[5]).string() : std::string();
    if (!optionValue.empty() && createOptions) {
      struct OptionsProbe { std::int32_t kind{}; std::int32_t pad{}; std::string value; } options;
      options.kind = static_cast<std::int32_t>(kind);
      options.value = optionValue;
      createOptions(&client, &options);
    } else {
      client = create(kind);
    }
    std::cout << "LYRA_CLI_CLIENT_CREATED kind=" << kind
              << " ok=" << (client ? "true" : "false") << '\n';
    if (!client) return 92;
    std::uintptr_t table = 0;
    std::memcpy(&table, client.get(), sizeof(table));
    std::cout << "LYRA_CLI_MODULE=" << cliModule << " LYRA_CLI_OBJECT=" << client.get() << " VTABLE="
              << reinterpret_cast<const void*>(table) << '\n';
    for (std::size_t i = 0; i < 32 && readable_pointer(reinterpret_cast<const void*>(table + i * sizeof(void*))); ++i) {
      std::uintptr_t entry = 0;
      std::memcpy(&entry, reinterpret_cast<const unsigned char*>(table) + i * sizeof(void*), sizeof(entry));
      const auto base = reinterpret_cast<std::uintptr_t>(cliModule);
      std::cout << "LYRA_CLI_VTABLE slot=" << i << " entry="
                << reinterpret_cast<const void*>(entry)
                << " rva=0x" << std::hex << (entry >= base ? entry - base : 0)
                << std::dec << '\n';
    }
    const auto imageBase = reinterpret_cast<std::uintptr_t>(cliModule);
    const auto* staticVtable = reinterpret_cast<const std::uintptr_t*>(imageBase + 0x621F70);
    for (std::size_t i = 0; i < 8; ++i) {
      const auto value = staticVtable[i];
      std::cout << "LYRA_CLI_STATIC_VTABLE slot=" << i << " value="
                << reinterpret_cast<const void*>(value) << " rva=0x" << std::hex
                << (value >= imageBase ? value - imageBase : 0) << std::dec << '\n';
    }
    dump_qwords("lyra-cli-client", client.get(), 0x180);
    return 0;
  }
  if (mode == L"lyra-cli-run") {
    const std::wstring cliPath = app_dir + L"\\lyra_cli_client.dll";
    HMODULE cliModule = LoadLibraryExW(
        cliPath.c_str(), nullptr,
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_USER_DIRS);
    if (!cliModule) return 93;
    using CreateInt = OpaqueShared(__cdecl*)(long);
    using CreateOptions = void(__cdecl*)(OpaqueShared*, const void*);
    auto create = require_symbol<CreateInt>(cliModule, kLyraCliCreateInt);
    auto createOptions = require_symbol<CreateOptions>(cliModule, kLyraCliCreateOptions);
    if (!create) return 94;
    OpaqueShared client;
    const std::string createValue = argc > 7 ? std::filesystem::path(argv[7]).string() : std::string();
    if (createValue.rfind("kind:", 0) == 0) {
      client = create(std::stol(createValue.substr(5)));
    } else if (createValue.rfind("opt:", 0) == 0 && createOptions) {
      const auto separator = createValue.find(':', 4);
      struct OptionsProbe { std::int32_t kind{}; std::int32_t pad{}; std::string value; } options;
      options.kind = separator == std::string::npos ? 0 : static_cast<std::int32_t>(std::stol(createValue.substr(4, separator - 4)));
      options.value = separator == std::string::npos ? std::string() : createValue.substr(separator + 1);
      createOptions(&client, &options);
    } else if (!createValue.empty() && createOptions) {
      struct OptionsProbe { std::int32_t kind{}; std::int32_t pad{}; std::string value; } options;
      options.value = createValue;
      createOptions(&client, &options);
    } else {
      client = create(0);
    }
    if (!client) return 95;
    std::uintptr_t table{};
    std::memcpy(&table, client.get(), sizeof(table));
    std::uintptr_t entry{};
    const std::size_t slot = argc > 5 ? static_cast<std::size_t>(std::stoul(std::filesystem::path(argv[5]).string())) : 2;
    std::memcpy(&entry, reinterpret_cast<const unsigned char*>(table) + slot * sizeof(void*), sizeof(entry));
    if (!entry) return 96;
    const std::string command = argc > 4 ? std::filesystem::path(argv[4]).string() : std::string();
    struct ByteRange { const char* begin; const char* end; } range{command.data(), command.data() + command.size()};
    struct RequestProbe { std::uint32_t kind{}; std::uint32_t flags{}; std::uint64_t words[16]{}; } request{};
    struct CliResponseProbe {
      std::int32_t code{};
      std::int32_t reserved{};
      std::string message;
      std::string result;
      std::string detail;
    } response{};
    std::vector<std::string> tokens;
    const std::string inputLayout = argc > 6 ? std::filesystem::path(argv[6]).string() : std::string("range");
    std::string output;
    OpaqueShared responseShared;
    std::cout << "LYRA_CLI_RUN slot=" << slot << " command_bytes=" << command.size() << " entry="
              << reinterpret_cast<const void*>(entry) << '\n';
    using Run = void*(__fastcall*)(void*, const void*, void*, void*);
    const void* first = &range;
    void* second = &output;
    if (inputLayout == "string") {
      first = &command;
      second = &output;
    } else if (inputLayout == "string-string") {
      first = &command;
      second = const_cast<char*>(command.data());
    } else if (inputLayout == "null") {
      first = nullptr;
      second = nullptr;
    } else if (inputLayout == "request-string") {
      first = &request;
      second = const_cast<std::string*>(&command);
    } else if (inputLayout == "shared-string") {
      first = &responseShared;
      second = const_cast<std::string*>(&command);
    } else if (inputLayout == "response-string") {
      first = &response;
      second = const_cast<std::string*>(&command);
    } else if (inputLayout == "string-callback") {
      first = &responseShared;
      second = const_cast<std::string*>(&command);
    } else if (inputLayout == "request-range") {
      first = &request;
      second = &range;
    } else if (inputLayout == "vector-string") {
      tokens.push_back(command);
      first = &tokens;
      second = const_cast<std::string*>(&command);
    }
    std::cout << "LYRA_CLI_RUN_LAYOUT " << inputLayout << '\n';
    std::function<void(const std::string&)> callback = [&](const std::string& value) {
      std::cout << "LYRA_CLI_CALLBACK_STRING bytes=" << value.size() << " value=" << value << '\n';
    };
    void* callbackArg = nullptr;
    if (inputLayout == "vector-string-callback" || inputLayout == "string-callback") {
      tokens.push_back(command);
      first = &tokens;
      second = const_cast<std::string*>(&command);
      callbackArg = &callback;
    }
    const auto result = reinterpret_cast<Run>(entry)(client.get(), first, second, callbackArg);
    std::cout << "LYRA_CLI_RUN_RETURN ptr=" << result << " output_bytes=" << output.size() << '\n';
    std::cout << "LYRA_CLI_RESPONSE_SHARED ptr=" << responseShared.get() << '\n';
    std::cout << "LYRA_CLI_RESPONSE code=" << response.code << " message=" << response.message
              << " result=" << response.result << " detail=" << response.detail << '\n';
    if (!output.empty()) std::cout << "LYRA_CLI_RUN_OUTPUT " << output << '\n';
    return 0;
  }
  if (mode == L"draft-export-inspect") {
    using Create = void*(__cdecl*)();
    auto create = require_symbol<Create>(module, kDraftExportCreate);
    std::cout << "DRAFT_EXPORT_CREATE_SYMBOL ok=" << (create ? "true" : "false") << '\n';
    if (!create) return 97;
    void* exporter = create();
    std::cout << "DRAFT_EXPORT_CREATED ok=" << (exporter ? "true" : "false") << " ptr=" << exporter << '\n';
    if (!exporter) return 98;
    std::uintptr_t table{};
    std::memcpy(&table, exporter, sizeof(table));
    const auto base = reinterpret_cast<std::uintptr_t>(module);
    for (std::size_t i = 0; i < 64 && readable_pointer(reinterpret_cast<const void*>(table + i * sizeof(void*))); ++i) {
      std::uintptr_t entry{};
      std::memcpy(&entry, reinterpret_cast<const unsigned char*>(table) + i * sizeof(void*), sizeof(entry));
      std::cout << "DRAFT_EXPORT_VTABLE slot=" << i << " entry=" << reinterpret_cast<const void*>(entry)
                << " rva=0x" << std::hex << (entry >= base ? entry - base : 0) << std::dec << '\n';
    }
    dump_qwords("draft-export", exporter, 0x400);
    return 0;
  }
  if (mode == L"draft-export-call") {
    using Create = void*(__cdecl*)();
    auto create = require_symbol<Create>(module, kDraftExportCreate);
    if (!create) return 99;
    void* exporter = create();
    if (!exporter) return 100;
    std::uintptr_t table{};
    std::memcpy(&table, exporter, sizeof(table));
    const std::size_t slot = argc > 4 ? static_cast<std::size_t>(std::stoul(std::filesystem::path(argv[4]).string())) : 1;
    std::uintptr_t entry{};
    std::memcpy(&entry, reinterpret_cast<const unsigned char*>(table) + slot * sizeof(void*), sizeof(entry));
    alignas(16) unsigned char safe[0x1000]{};
    using Call = bool(__fastcall*)(void*, void*, void*, void*, void*, void*, void*, void*, void*);
    std::cout << "DRAFT_EXPORT_CALL slot=" << slot << " entry=" << reinterpret_cast<const void*>(entry) << '\n';
    const bool ok = reinterpret_cast<Call>(entry)(exporter, nullptr, nullptr, safe, nullptr, nullptr, nullptr, nullptr, nullptr);
    std::cout << "DRAFT_EXPORT_CALL_RETURN ok=" << (ok ? "true" : "false") << '\n';
    return ok ? 0 : 101;
  }
  if (mode == L"draft-export-real") {
    using Create = void*(__cdecl*)();
    using Parse = OpaqueShared(__cdecl*)(const std::string&);
    auto create = require_symbol<Create>(module, kDraftExportCreate);
    auto parse = require_symbol<Parse>(module, kGetDraftFromJson);
    if (!create || !parse) return 102;
    void* exporter = create();
    const std::string json = read_file(argv[2]);
    OpaqueShared draft = parse(json);
    if (!exporter || !draft) {
      std::cout << "DRAFT_EXPORT_REAL_SETUP exporter=" << (exporter ? "true" : "false")
                << " draft=" << (draft ? "true" : "false") << '\n';
      return 103;
    }
    const std::string outputPath = argc > 4 ? std::filesystem::path(argv[4]).string()
                                            : (std::filesystem::temp_directory_path() / "capcut-native-real.mp4").string();
    const std::int64_t duration = argc > 5 ? std::stoll(std::filesystem::path(argv[5]).string()) : 64933333;
    std::string output = outputPath;
    std::string extra1;
    std::string extra2;
    std::uintptr_t table{};
    std::memcpy(&table, exporter, sizeof(table));
    std::uintptr_t entry{};
    std::memcpy(&entry, reinterpret_cast<const unsigned char*>(table) + 2 * sizeof(void*), sizeof(entry));
    using ExportCall = bool(__fastcall*)(void*, std::int64_t, const void*, const std::string*,
                                         const void*, const void*, const void*, const void*, const void*);
    std::cout << "DRAFT_EXPORT_REAL slot=2 duration=" << duration << " output=" << output << '\n';
    const bool ok = reinterpret_cast<ExportCall>(entry)(
        exporter, duration, &draft, &output, nullptr, nullptr, &extra1, &extra2, nullptr);
    std::cout << "DRAFT_EXPORT_REAL_RETURN ok=" << (ok ? "true" : "false")
              << " exists=" << (std::filesystem::exists(output) ? "true" : "false") << '\n';
    return ok ? 0 : 104;
  }
  if (mode == L"parse") {
    const std::string json = read_file(argv[2]);
    if (json.empty()) {
      std::cerr << "DRAFT_READ_FAILED\n";
      return 66;
    }
    using Function = OpaqueShared(__cdecl*)(const std::string&);
    auto function = require_symbol<Function>(module, kGetDraftFromJson);
    if (!function) return 67;
    auto draft = function(json);
    std::cout << "DRAFT_PARSED ok=" << (draft ? "true" : "false")
              << " bytes=" << json.size() << '\n';
    return draft ? 0 : 68;
  }

  if (mode == L"utils") {
    using Function = OpaqueShared(__cdecl*)();
    auto function = require_symbol<Function>(module, kCreateVeUtils);
    if (!function) return 69;
    auto utils = function();
    std::cout << "VE_UTILS_CREATED ok=" << (utils ? "true" : "false") << '\n';
    return utils ? 0 : 70;
  }

  if (mode == L"editor") {
    using Function = OpaqueShared(__cdecl*)();
    auto function = require_symbol<Function>(module, kCreateVeEditorPc);
    if (!function) return 71;
    auto editor = function();
    std::cout << "VE_EDITOR_CREATED ok=" << (editor ? "true" : "false") << '\n';
    if (editor) {
      inspect_object("editor", editor.get(), module, 0x1000);
      std::uintptr_t table{};
      std::memcpy(&table, editor.get(), sizeof(table));
      const auto base = reinterpret_cast<std::uintptr_t>(module);
      for (std::size_t i = 0; i < 64 && readable_pointer(reinterpret_cast<const void*>(table + i * sizeof(void*))); ++i) {
        std::uintptr_t entry{};
        std::memcpy(&entry, reinterpret_cast<const unsigned char*>(table) + i * sizeof(void*), sizeof(entry));
        std::cout << "EDITOR_VTABLE slot=" << i << " entry=" << reinterpret_cast<const void*>(entry)
                  << " rva=0x" << std::hex << (entry >= base ? entry - base : 0) << std::dec << '\n';
      }
    }
    return editor ? 0 : 72;
  }

  if (mode == L"draft-store-inspect") {
    using VeCtor = void*(__fastcall*)(void*, long);
    using VeDtor = void(__fastcall*)(void*);
    using VeInit = bool(__fastcall*)(void*, const void*);
    using VeGetConfig = void*(__fastcall*)(void*, OpaqueShared*);
    using GlobalInit = void(__fastcall*)(const void*);
    using ManagerCtor = void*(__fastcall*)(void*, const std::string&, const std::string&, bool, bool);
    using ManagerDtor = void(__fastcall*)(void*);
    using FindStores = void(__fastcall*)(void*, std::vector<OpaqueShared>*, const std::string&);
    using StoreOpen = bool(__fastcall*)(void*);
    using StoreJsonFile = void*(__fastcall*)(void*, std::string*);
    using StoreReadDraftJson = void*(__fastcall*)(void*, void*);
    auto veCtor = require_symbol<VeCtor>(module, kVeWrapperCtor);
    auto veDtor = require_symbol<VeDtor>(module, kVeWrapperDtor);
    auto veInit = require_symbol<VeInit>(module, kVeWrapperInit);
    auto veGetConfig = require_symbol<VeGetConfig>(module, kVeWrapperGetConfig);
    auto globalInit = require_symbol<GlobalInit>(module, kVeGlobalConfigInit);
    auto managerCtor = require_symbol<ManagerCtor>(module, kDraftStoreManagerCtor);
    auto managerDtor = require_symbol<ManagerDtor>(module, kDraftStoreManagerDtor);
    auto findStores = require_symbol_fragment<FindStores>(module, "findDraftStoreFromPath@DraftStoreManager");
    auto storeOpen = require_symbol<StoreOpen>(module, kStoreWrapperOpen);
    auto storeJsonFile = require_symbol<StoreJsonFile>(module, kStoreWrapperDraftJsonFile);
    auto storeReadDraftJson = require_symbol_fragment<StoreReadDraftJson>(module, "readDraftJson@StoreWrapper");
    if (!veCtor || !veDtor || !veInit || !veGetConfig || !globalInit || !managerCtor || !managerDtor || !findStores || !storeOpen || !storeJsonFile || !storeReadDraftJson) return 120;
    alignas(16) unsigned char veStorage[0x10000]{};
    veCtor(veStorage, 9201);
    const bool veInitialized = veInit(veStorage, nullptr);
    OpaqueShared veConfig;
    veGetConfig(veStorage, &veConfig);
    std::cout << "DRAFT_STORE_VE_INIT ok=" << (veInitialized ? "true" : "false")
              << " config=" << (veConfig ? "true" : "false") << '\n';
    if (!veInitialized || !veConfig) {
      veDtor(veStorage);
      return 120;
    }
    globalInit(veConfig.get());
    const std::filesystem::path projectPath = std::filesystem::path(argv[2]).parent_path();
    const std::filesystem::path rootPath = projectPath.parent_path();
    const std::string root = rootPath.string();
    const std::string project = projectPath.string();
    alignas(16) unsigned char managerStorage[0x10000]{};
    std::cout << "DRAFT_STORE_MANAGER_CTOR_BEGIN root=" << root << '\n';
    managerCtor(managerStorage, root, project, false, false);
    std::cout << "DRAFT_STORE_MANAGER_CTOR_DONE\n";
    std::vector<OpaqueShared> stores;
    findStores(managerStorage, &stores, project);
    std::cout << "DRAFT_STORE_FIND count=" << stores.size() << " root=" << root << " project=" << project << '\n';
    for (std::size_t index = 0; index < stores.size(); ++index) {
      auto& store = stores[index];
      std::cout << "DRAFT_STORE index=" << index << " ok=" << (store ? "true" : "false") << '\n';
      if (!store) continue;
      const bool opened = storeOpen(store.get());
      std::cout << "DRAFT_STORE_OPEN index=" << index << " ok=" << (opened ? "true" : "false") << '\n';
      std::string jsonFile;
      storeJsonFile(store.get(), &jsonFile);
      std::cout << "DRAFT_STORE_JSON_FILE index=" << index << " path=" << jsonFile << '\n';
      alignas(16) unsigned char readResult[0x200]{};
      storeReadDraftJson(store.get(), readResult);
      std::cout << "DRAFT_STORE_READ_RESULT index=" << index << " address=" << static_cast<void*>(readResult) << '\n';
      dump_qwords("draft-store-read-result", readResult, sizeof(readResult));
    }
    managerDtor(managerStorage);
    veDtor(veStorage);
    return stores.empty() ? 121 : 0;
  }

  if (mode == L"newwrapper-seq-null") {
    using CreateEditor = OpaqueShared(__cdecl*)();
    using NewWrapperConstructor = void*(__fastcall*)(void*, void*, const void*, long);
    using NewWrapperDestructor = void(__fastcall*)(void*);
    using CreateSeq = void*(__fastcall*)(void*, OpaqueShared*);
    using CurSeq = void*(__fastcall*)(void*, OpaqueShared*);
    using SetSeq = void(__fastcall*)(void*, OpaqueShared, bool);
    auto createEditor = require_symbol<CreateEditor>(module, kCreateVeEditorPc);
    auto constructor = require_symbol<NewWrapperConstructor>(module, kNewVeWrapperCtor);
    auto destructor = require_symbol<NewWrapperDestructor>(module, kNewVeWrapperDtor);
    auto createSeq = require_symbol<CreateSeq>(module, kNewVeWrapperCreateSubSeq);
    auto curSeq = require_symbol<CurSeq>(module, kNewVeWrapperCurEditSeq);
    auto setSeq = require_symbol<SetSeq>(module, kNewVeWrapperSetCurEditSeq);
    if (!createEditor || !constructor || !destructor || !createSeq || !curSeq || !setSeq) return 105;
    OpaqueShared editor = createEditor();
    alignas(16) unsigned char storage[16384]{};
    constructor(storage, &editor, nullptr, 0);
    std::cout << "NEWWRAPPER_NULL_CREATED\n";
    OpaqueShared created;
    createSeq(storage, &created);
    std::cout << "NEWWRAPPER_CREATE_SEQ ok=" << (created ? "true" : "false") << '\n';
    OpaqueShared current;
    curSeq(storage, &current);
    std::cout << "NEWWRAPPER_CUR_SEQ ok=" << (current ? "true" : "false") << '\n';
    if (created) setSeq(storage, created, true);
    OpaqueShared after;
    curSeq(storage, &after);
    std::cout << "NEWWRAPPER_AFTER_SEQ ok=" << (after ? "true" : "false") << '\n';
    if (created) inspect_object("sequence", created.get(), module, 0x800);
    destructor(storage);
    return created ? 0 : 106;
  }

  if (mode == L"sequence-clone") {
    using Clone = OpaqueShared(__cdecl*)(long, long, const std::string&);
    auto clone = require_symbol<Clone>(module, kCloneSubSequence);
    if (!clone) return 107;
    const std::string source = argc > 4 ? std::filesystem::path(argv[4]).string() : std::filesystem::path(argv[2]).parent_path().string();
    OpaqueShared sequence = clone(0, 0, source);
    std::cout << "SEQUENCE_CLONE source=" << source << " ok=" << (sequence ? "true" : "false") << '\n';
    if (sequence) inspect_object("sequence-clone", sequence.get(), module, 0x800);
    return sequence ? 0 : 108;
  }

  if (mode == L"newwrapper-direct") {
    using CreateEditor = OpaqueShared(__cdecl*)();
    using NewWrapperConstructor = void*(__fastcall*)(void*, void*, const void*, long);
    using NewWrapperDestructor = void(__fastcall*)(void*);
    using NewWrapperInit = void(__fastcall*)(void*);
    using NewWrapperEditor = void*(__fastcall*)(void*, OpaqueShared*);
    using NewWrapperPrepare = bool(__fastcall*)(void*);
    auto createEditor = require_symbol<CreateEditor>(module, kCreateVeEditorPc);
    using BootstrapConstructor = void*(__fastcall*)(void*, long);
    using BootstrapDestructor = void(__fastcall*)(void*);
    using BootstrapInit = bool(__fastcall*)(void*, const void*);
    using BootstrapGetConfig = void*(__fastcall*)(void*, OpaqueShared*);
    auto bootstrapConstructor = require_symbol<BootstrapConstructor>(module, kVeWrapperCtor);
    auto bootstrapDestructor = require_symbol<BootstrapDestructor>(module, kVeWrapperDtor);
    auto bootstrapInit = require_symbol<BootstrapInit>(module, kVeWrapperInit);
    using BootstrapInitWithName = bool(__fastcall*)(void*, const void*, const std::string&);
    auto bootstrapInitWithName = require_symbol<BootstrapInitWithName>(module, kVeWrapperInitWithName);
    auto bootstrapGetConfig = require_symbol<BootstrapGetConfig>(module, kVeWrapperGetConfig);
    using BootstrapGetContext = void*(__fastcall*)(void*, OpaqueShared*);
    auto bootstrapGetContext = require_symbol<BootstrapGetContext>(module, kVeWrapperGetContext);
    auto constructor = require_symbol<NewWrapperConstructor>(module, kNewVeWrapperCtor);
    auto destructor = require_symbol<NewWrapperDestructor>(module, kNewVeWrapperDtor);
    auto initWrapper = require_symbol<NewWrapperInit>(module, kNewVeWrapperInit);
    auto getEditor = require_symbol<NewWrapperEditor>(module, kNewVeWrapperEditor);
    auto prepare = require_symbol<NewWrapperPrepare>(module, kNewVeWrapperPrepare);
    if (!createEditor || !bootstrapConstructor || !bootstrapDestructor || !bootstrapInit ||
        !bootstrapInitWithName ||
        !bootstrapGetConfig || !bootstrapGetContext || !constructor || !destructor || !initWrapper || !getEditor || !prepare) return 82;
    OpaqueShared editor = createEditor();
    std::cout << "EDITOR_FOR_NEWWRAPPER ok=" << (editor ? "true" : "false") << '\n';
    if (!editor) return 83;
    alignas(16) unsigned char bootstrapStorage[16384]{};
    bootstrapConstructor(bootstrapStorage, 9101);
    const bool pathContext = argc > 4 && std::wstring(argv[4]) == L"path-context";
    const std::string pathName = std::filesystem::path(argv[2]).parent_path().string();
    const bool bootstrapOk = pathContext
        ? bootstrapInitWithName(bootstrapStorage, nullptr, pathName)
        : bootstrapInit(bootstrapStorage, nullptr);
    if (!bootstrapOk) {
      bootstrapDestructor(bootstrapStorage);
      return 85;
    }
    OpaqueShared config;
    bootstrapGetConfig(bootstrapStorage, &config);
    OpaqueShared context;
    bootstrapGetContext(bootstrapStorage, &context);
    std::cout << "NEWWRAPPER_CONFIG ok=" << (config ? "true" : "false") << '\n';
    std::cout << "NEWWRAPPER_CONTEXT ok=" << (context ? "true" : "false") << '\n';
    if (!config) {
      bootstrapDestructor(bootstrapStorage);
      return 86;
    }
    if (argc > 4 && std::wstring(argv[4]) == L"config-only") {
      inspect_object("new-wrapper-config", config.get(), module, 0x400);
      bootstrapDestructor(bootstrapStorage);
      return 0;
    }
    alignas(16) unsigned char storage[16384]{};
    // The constructor expects the raw editor interface pointer, not the
    // address of the local std::shared_ptr wrapper. Passing &editor corrupts
    // the native object during construction.
    const bool nullContext = argc > 4 && std::wstring(argv[4]) == L"null-context";
    const bool useContext = argc > 4 && std::wstring(argv[4]) == L"context";
    const long constructorKind = argc > 5 ? std::stol(std::filesystem::path(argv[5]).string()) : 0;
    constructor(storage, nullContext ? nullptr : (useContext ? context.get() : editor.get()), config.get(), constructorKind);
    std::cout << "NEWWRAPPER_CREATED\n";
    if (argc > 4 && std::wstring(argv[4]) == L"construct-only") {
      inspect_object("new-wrapper", storage, module, 0x1000);
      destructor(storage);
      bootstrapDestructor(bootstrapStorage);
      return 0;
    }
    if (argc > 4 && std::wstring(argv[4]) == L"prepare-only") {
      const bool preparedOnly = prepare(storage);
      std::cout << "NEWWRAPPER_PREPARE_ONLY ok=" << (preparedOnly ? "true" : "false") << '\n';
      destructor(storage);
      bootstrapDestructor(bootstrapStorage);
      return preparedOnly ? 0 : 84;
    }
    initWrapper(storage);
    OpaqueShared initialized;
    getEditor(storage, &initialized);
    std::cout << "NEWWRAPPER_INIT editor=" << (initialized ? "true" : "false") << '\n';
    const bool prepared = prepare(storage);
    std::cout << "NEWWRAPPER_PREPARE ok=" << (prepared ? "true" : "false") << '\n';
    destructor(storage);
    bootstrapDestructor(bootstrapStorage);
    return initialized && prepared ? 0 : 84;
  }

  if (mode == L"newwrapper-from-path") {
    using CreateEditor = OpaqueShared(__cdecl*)();
    using BootstrapConstructor = void*(__fastcall*)(void*, long);
    using BootstrapDestructor = void(__fastcall*)(void*);
    using BootstrapInitWithName = bool(__fastcall*)(void*, const void*, const std::string&);
    using BootstrapGetConfig = void*(__fastcall*)(void*, OpaqueShared*);
    using NewWrapperConstructor = void*(__fastcall*)(void*, void*, const void*, long);
    using NewWrapperDestructor = void(__fastcall*)(void*);
    using NewWrapperInit = void(__fastcall*)(void*);
    using ConfigInit = void(__fastcall*)(const void*);
    auto createEditor = require_symbol<CreateEditor>(module, kCreateVeEditorPc);
    auto bootstrapConstructor = require_symbol<BootstrapConstructor>(module, kVeWrapperCtor);
    auto bootstrapDestructor = require_symbol<BootstrapDestructor>(module, kVeWrapperDtor);
    auto bootstrapInitWithName = require_symbol<BootstrapInitWithName>(module, kVeWrapperInitWithName);
    auto bootstrapGetConfig = require_symbol<BootstrapGetConfig>(module, kVeWrapperGetConfig);
    auto constructor = require_symbol<NewWrapperConstructor>(module, kNewVeWrapperCtor);
    auto destructor = require_symbol<NewWrapperDestructor>(module, kNewVeWrapperDtor);
    auto initWrapper = require_symbol<NewWrapperInit>(module, kNewVeWrapperInit);
    auto veAbConfigInit = require_symbol<ConfigInit>(module, kVeAbConfigInit);
    auto initVeAbConfig = require_symbol<ConfigInit>(module, kInitVeAbConfig);
    auto initVeConfig = require_symbol<ConfigInit>(module, kVeWrapperInitVeConfig);
    if (!createEditor || !bootstrapConstructor || !bootstrapDestructor || !bootstrapInitWithName ||
        !bootstrapGetConfig || !constructor || !destructor || !initWrapper) return 89;
    const std::string name = argc > 4 ? std::filesystem::path(argv[4]).string()
                                      : std::filesystem::path(argv[2]).parent_path().string();
    OpaqueShared editor = createEditor();
    alignas(16) unsigned char bootstrapStorage[16384]{};
    bootstrapConstructor(bootstrapStorage, 9103);
    const bool bootOk = bootstrapInitWithName(bootstrapStorage, nullptr, name);
    std::cout << "PATH_WRAPPER_INIT ok=" << (bootOk ? "true" : "false") << '\n';
    OpaqueShared config;
    bootstrapGetConfig(bootstrapStorage, &config);
    std::cout << "PATH_WRAPPER_CONFIG ok=" << (config ? "true" : "false") << '\n';
    if (!bootOk || !config || !editor) {
      bootstrapDestructor(bootstrapStorage);
      return 90;
    }
    if (veAbConfigInit) veAbConfigInit(config.get());
    if (initVeAbConfig) initVeAbConfig(config.get());
    if (initVeConfig) initVeConfig(config.get());
    std::cout << "PATH_CONFIG_INITIALIZED\n";
    alignas(16) unsigned char storage[16384]{};
    constructor(storage, editor.get(), config.get(), 0);
    std::cout << "PATH_NEWWRAPPER_CREATED\n";
    const bool noInit = argc > 5 && std::wstring(argv[5]) == L"noinit";
    if (!noInit) {
      initWrapper(storage);
      std::cout << "PATH_NEWWRAPPER_INIT\n";
    } else {
      inspect_object("path-new-wrapper", storage, module, 0x1000);
    }
    destructor(storage);
    bootstrapDestructor(bootstrapStorage);
    return 0;
  }

  if (mode == L"vewrapper-null") {
    using Constructor = void*(__fastcall*)(void*, long);
    using Destructor = void(__fastcall*)(void*);
    using Init = bool(__fastcall*)(void*, const void*);
    auto constructor = require_symbol<Constructor>(module, kVeWrapperCtor);
    auto destructor = require_symbol<Destructor>(module, kVeWrapperDtor);
    auto init = require_symbol<Init>(module, kVeWrapperInit);
    if (!constructor || !destructor || !init) return 74;
    alignas(16) unsigned char storage[16384]{};
    constructor(storage, 1);
    std::cout << "VE_WRAPPER_CREATED\n";
    const bool ok = init(storage, nullptr);
    std::cout << "VE_WRAPPER_INIT_NULL ok=" << (ok ? "true" : "false") << '\n';
    destructor(storage);
    return ok ? 0 : 75;
  }

  if (mode == L"vewrapper-path") {
    using Constructor = void*(__fastcall*)(void*, long);
    using Destructor = void(__fastcall*)(void*);
    using InitWithName = bool(__fastcall*)(void*, const void*, const std::string&);
    using GetConfig = void*(__fastcall*)(void*, OpaqueShared*);
    auto constructor = require_symbol<Constructor>(module, kVeWrapperCtor);
    auto destructor = require_symbol<Destructor>(module, kVeWrapperDtor);
    auto initWithName = require_symbol<InitWithName>(module, kVeWrapperInitWithName);
    auto getConfig = require_symbol<GetConfig>(module, kVeWrapperGetConfig);
    if (!constructor || !destructor || !initWithName || !getConfig) return 74;
    const std::string name = argc > 4 ? std::filesystem::path(argv[4]).string()
                                      : std::filesystem::path(argv[2]).parent_path().string();
    alignas(16) unsigned char storage[16384]{};
    constructor(storage, 9102);
    const bool ok = initWithName(storage, nullptr, name);
    std::cout << "VE_WRAPPER_INIT_WITH_NAME ok=" << (ok ? "true" : "false") << '\n';
    OpaqueShared config;
    getConfig(storage, &config);
    std::cout << "VE_WRAPPER_PATH_CONFIG ok=" << (config ? "true" : "false") << '\n';
    if (config) {
      inspect_object("ve-wrapper-path-config", config.get(), module, 0x400);
      dump_qwords("ve-wrapper-path-config", config.get(), 0x700);
    }
    destructor(storage);
    return ok ? 0 : 75;
  }

  if (mode == L"session-draft" || mode == L"session-inspect" || mode == L"session-load" ||
      mode == L"session-router-init" || mode == L"session-init-wrapper" || mode == L"session-service" ||
      mode == L"session-open-one" || mode == L"session-open-direct") {
    const std::string json = read_file(argv[2]);
    if (json.empty()) return 76;
    using ParseDraft = OpaqueShared(__cdecl*)(const std::string&);
    using Constructor = void*(__fastcall*)(void*, long);
    using Destructor = void(__fastcall*)(void*);
    using Init = bool(__fastcall*)(void*, const void*);
    using GetConfig = void*(__fastcall*)(void*, OpaqueShared*);
    using ServerInstance = void*(__cdecl*)();
    using ServerStartup = void(__fastcall*)(void*, const void*);
    using VeGlobalConfigInit = void(__fastcall*)(const void*);
    using ServerOpenSession = long(__fastcall*)(
        void*, const void*, const std::string&, const std::string&);
    using ServerOpenSessionOne = long(__fastcall*)(void*, const void*, const std::string&);
    using SessionOpen = void(__fastcall*)(void*, long, const void*, const std::string&);
    using ServerGetSession = void*(__fastcall*)(void*, OpaqueShared*, long);
    using ServerShutdown = void(__fastcall*)(void*);
    using DraftTransaction = void*(__fastcall*)(
        void*, OpaqueShared*, const std::function<void(OpaqueShared)>*, long);
    using ServerDraftTransaction = void*(__fastcall*)(
        void*, OpaqueShared*, long, const std::function<void(OpaqueShared)>*, long);
    using GetVeWrapper = void*(__fastcall*)(void*, OpaqueShared*);
    using InitVeWrapper = bool(__fastcall*)(void*, const void*);
    using FocusedTimelineEditorId = long(__fastcall*)(void*);
    using TimelineEditor = void*(__fastcall*)(void*, OpaqueShared*, long);
    using DraftCopyAssign = void*(__fastcall*)(void*, const void*);
    using SerializeDraft = bool(__cdecl*)(const OpaqueShared&, std::string&);

    auto parseDraft = require_symbol<ParseDraft>(module, kGetDraftFromJson);
    auto constructor = require_symbol<Constructor>(module, kVeWrapperCtor);
    auto destructor = require_symbol<Destructor>(module, kVeWrapperDtor);
    auto init = require_symbol<Init>(module, kVeWrapperInit);
    auto getConfig = require_symbol<GetConfig>(module, kVeWrapperGetConfig);
    auto serverInstance = require_symbol<ServerInstance>(module, kServerInstance);
    auto serverStartup = require_symbol<ServerStartup>(module, kServerStartup);
    auto veGlobalConfigInit = require_symbol<VeGlobalConfigInit>(module, kVeGlobalConfigInit);
    auto serverOpenSession = require_symbol<ServerOpenSession>(module, kServerOpenSession);
    auto serverOpenSessionOne = require_symbol<ServerOpenSessionOne>(module, kServerOpenSessionOne);
    auto sessionOpen = require_symbol<SessionOpen>(module, kSessionOpen);
    auto serverGetSession = require_symbol<ServerGetSession>(module, kServerGetSession);
    auto serverShutdown = require_symbol<ServerShutdown>(module, kServerShutdown);
    auto serverDraftTransaction = require_symbol<ServerDraftTransaction>(module, kServerDraftTransaction);
    auto draftTransaction = require_symbol<DraftTransaction>(module, kSessionDraftTransaction);
    auto getVeWrapper = require_symbol<GetVeWrapper>(module, kSessionGetVeWrapper);
    auto initVeWrapper = require_symbol<InitVeWrapper>(module, kSessionInitVeWrapper);
    auto focusedTimelineEditorId = require_symbol<FocusedTimelineEditorId>(
        module, kVeWrapperFocusedTimelineEditorId);
    auto timelineEditor = require_symbol<TimelineEditor>(module, kVeWrapperTimelineEditor);
    auto draftCopyAssign = require_symbol<DraftCopyAssign>(module, kDraftCopyAssign);
    auto serializeDraft = require_symbol<SerializeDraft>(module, kGetJsonStrFromDraft);
    if (!parseDraft || !constructor || !destructor || !init || !getConfig ||
        !serverInstance || !serverStartup || !veGlobalConfigInit || !serverOpenSession || !serverOpenSessionOne || !sessionOpen || !serverGetSession || !serverShutdown ||
        !serverDraftTransaction ||
        !draftTransaction || !getVeWrapper || !initVeWrapper || !focusedTimelineEditorId || !timelineEditor ||
        !draftCopyAssign || !serializeDraft) {
      return 77;
    }

    OpaqueShared parsed = parseDraft(json);
    if (!parsed) return 78;
    alignas(16) unsigned char bootstrapStorage[16384]{};
    constructor(bootstrapStorage, 9001);
    if (!init(bootstrapStorage, nullptr)) return 79;
    OpaqueShared config;
    getConfig(bootstrapStorage, &config);
    std::cout << "VE_DEFAULT_CONFIG ok=" << (config ? "true" : "false") << '\n';
    if (!config) {
      destructor(bootstrapStorage);
      return 80;
    }

    // argv[4] is the actual CapCut draft directory and argv[5] is the
    // session name.  Keep the old flag-only form working, but do not mistake
    // a flag for the draft path: the native server must receive the local
    // project directory in order to resolve its store.
    const bool legacyNewWrapper = argc > 4 && std::wstring(argv[4]) == L"newwrapper";
    const bool rawDraftArgument = argc > 4 && std::wstring(argv[4]) == L"raw-json";
    const bool rawSessionArgument = argc > 5 && std::wstring(argv[5]) == L"raw-json-name";
    const std::string sessionName = rawSessionArgument
                                        ? json
                                        : ((!legacyNewWrapper && argc > 5)
                                        ? std::filesystem::path(argv[5]).string()
                                        : "track-content-local-export");
    const std::string draftPath = rawDraftArgument
                                      ? json
                                      : ((!legacyNewWrapper && argc > 4)
                                      ? std::filesystem::path(argv[4]).string()
                                      : std::filesystem::path(argv[2]).parent_path().string());
    const bool requestNewWrapper = legacyNewWrapper || (argc > 6 && std::wstring(argv[6]) == L"newwrapper");
    const bool requestNoInit = (argc > 5 && legacyNewWrapper && std::wstring(argv[5]) == L"noinit") ||
                               (argc > 7 && std::wstring(argv[7]) == L"noinit");
    veGlobalConfigInit(config.get());
    std::cout << "VE_GLOBAL_CONFIG_INITIALIZED\n";
    void* server = serverInstance();
    serverStartup(server, nullptr);
    std::cout << "SERVER_STARTED\n";
    const long sessionId = mode == L"session-open-one"
                               ? serverOpenSessionOne(server, config.get(), rawDraftArgument ? json : draftPath)
                               : serverOpenSession(server, config.get(), sessionName, draftPath);
    std::cout << "SESSION_OPENED id=" << sessionId << '\n';
    OpaqueShared session;
    serverGetSession(server, &session, sessionId);
    std::cout << "SESSION_FETCHED ok=" << (session ? "true" : "false") << '\n';
    if (!session) {
      serverShutdown(server);
      destructor(bootstrapStorage);
      return 81;
    }

    if (mode == L"session-open-direct") {
      sessionOpen(session.get(), sessionId, config.get(), rawDraftArgument ? json : draftPath);
      std::cout << "SESSION_OPEN_DIRECT_CALLED\n";
    }

    if (mode == L"session-service") {
      using PumpOnce = bool(__fastcall*)(void*);
      auto pumpOnce = require_symbol<PumpOnce>(module, kServerPumpOnce);
      std::uintptr_t service{};
      std::memcpy(&service, reinterpret_cast<const unsigned char*>(session.get()) + 0x28, sizeof(service));
      const std::string method = argc > 6 ? std::filesystem::path(argv[6]).string() : "getWorkingDraft";
      std::cout << "DRAFT_SERVICE method=" << method << '\n';
      std::atomic<bool> pumping{true};
      std::thread pumpThread;
      if (pumpOnce) {
        pumpThread = std::thread([&]() {
          while (pumping.load(std::memory_order_relaxed)) {
            pumpOnce(server);
            Sleep(1);
          }
        });
      }
      OpaqueShared response = invoke_draft_service(module, reinterpret_cast<void*>(service), method, 0);
      pumping.store(false, std::memory_order_relaxed);
      if (pumpThread.joinable()) pumpThread.join();
      std::cout << "DRAFT_SERVICE_RESPONSE ok=" << (response ? "true" : "false") << '\n';
      const bool responseOk = static_cast<bool>(response);
      if (response) {
        std::string roundTrip;
        const bool serialized = serializeDraft(response, roundTrip);
        std::cout << "DRAFT_SERVICE_SERIALIZED ok=" << (serialized ? "true" : "false")
                  << " bytes=" << roundTrip.size() << '\n';
      }
      response.reset();
      session.reset();
      serverShutdown(server);
      config.reset();
      destructor(bootstrapStorage);
      return responseOk ? 0 : 81;
    }

    if (mode == L"session-init-wrapper") {
      const bool initialized = initVeWrapper(session.get(), config.get());
      std::cout << "SESSION_INIT_VE_WRAPPER ok=" << (initialized ? "true" : "false") << '\n';
    }

    if (mode == L"session-load" || mode == L"session-router-init") {
      std::uintptr_t service{};
      std::memcpy(&service, reinterpret_cast<const unsigned char*>(session.get()) + 0x28, sizeof(service));
      std::uintptr_t table{};
      if (readable_pointer(reinterpret_cast<const void*>(service))) {
        std::memcpy(&table, reinterpret_cast<const void*>(service), sizeof(table));
      }
      std::uintptr_t entry{};
      if (readable_pointer(reinterpret_cast<const void*>(table), 8 * sizeof(void*))) {
        const std::size_t slot = mode == L"session-router-init" ? 3 : 6;
        std::memcpy(&entry, reinterpret_cast<const unsigned char*>(table) + slot * sizeof(void*), sizeof(entry));
      }
      std::cout << "SERVICE_LOAD service=" << reinterpret_cast<const void*>(service)
                << " entry=" << reinterpret_cast<const void*>(entry) << '\n';
      using ServiceLoad = void(__fastcall*)(void*, void*, long, const void*);
      if (entry) {
        if (mode == L"session-router-init") {
          using RouterInit = void(__fastcall*)(void*);
          reinterpret_cast<RouterInit>(entry)(reinterpret_cast<void*>(service));
        } else {
          reinterpret_cast<ServiceLoad>(entry)(reinterpret_cast<void*>(service), parsed.get(), 0, nullptr);
        }
        std::cout << "SERVICE_LOAD_CALLED\n";
      }
    }

    OpaqueShared serverCurrent;
    std::function<void(OpaqueShared)> serverMutation = [&](OpaqueShared) {};
    serverDraftTransaction(server, &serverCurrent, sessionId, &serverMutation, 0);
    std::cout << "SERVER_DRAFT_TRANSACTION current=" << (serverCurrent ? "true" : "false") << '\n';

    if (mode == L"session-inspect") {
      inspect_object("session", session.get(), module, 0x300);
      std::unordered_set<std::uintptr_t> sessionVisited;
      find_vtable_graph("session", session.get(), module, 0x300, 1, sessionVisited);
      dump_vtable("session", session.get(), module, 24);
      std::uintptr_t service{};
      std::memcpy(&service, reinterpret_cast<const unsigned char*>(session.get()) + 0x28, sizeof(service));
      if (readable_pointer(reinterpret_cast<const void*>(service))) {
        dump_vtable("session-service", reinterpret_cast<const void*>(service), module, 32);
      }
    }

    OpaqueShared veWrapper;
    getVeWrapper(session.get(), &veWrapper);
    std::cout << "SESSION_VE_WRAPPER ok=" << (veWrapper ? "true" : "false") << '\n';
    if (mode == L"session-init-wrapper" && veWrapper) {
      OpaqueShared sessionConfig;
      getConfig(veWrapper.get(), &sessionConfig);
      std::cout << "SESSION_INIT_WRAPPER_CONFIG ok=" << (sessionConfig ? "true" : "false") << '\n';
      if (sessionConfig) {
        const bool initialized = initVeWrapper(session.get(), sessionConfig.get());
        std::cout << "SESSION_INIT_VE_WRAPPER_SESSION_CONFIG ok="
                  << (initialized ? "true" : "false") << '\n';
      }
    }
    if (veWrapper) {
      if (requestNewWrapper) {
        using CreateEditor = OpaqueShared(__cdecl*)();
        using NewWrapperConstructor = void*(__fastcall*)(void*, void*, const void*, long);
        using NewWrapperDestructor = void(__fastcall*)(void*);
        using NewWrapperInit = void(__fastcall*)(void*);
        auto createEditor = require_symbol<CreateEditor>(module, kCreateVeEditorPc);
        auto newConstructor = require_symbol<NewWrapperConstructor>(module, kNewVeWrapperCtor);
        auto newDestructor = require_symbol<NewWrapperDestructor>(module, kNewVeWrapperDtor);
        auto newInit = require_symbol<NewWrapperInit>(module, kNewVeWrapperInit);
        if (!createEditor || !newConstructor || !newDestructor || !newInit) return 87;
        OpaqueShared sessionConfig;
        getConfig(veWrapper.get(), &sessionConfig);
        std::cout << "SESSION_WRAPPER_CONFIG ok=" << (sessionConfig ? "true" : "false") << '\n';
        OpaqueShared editor = createEditor();
        std::cout << "SESSION_NEWWRAPPER_EDITOR ok=" << (editor ? "true" : "false") << '\n';
        if (!sessionConfig || !editor) return 88;
        alignas(16) unsigned char newStorage[16384]{};
        newConstructor(newStorage, editor.get(), sessionConfig.get(), 0);
        std::cout << "SESSION_NEWWRAPPER_CREATED\n";
        if (requestNoInit) {
          inspect_object("session-new-wrapper", newStorage, module, 0x1000);
        } else {
          newInit(newStorage);
          std::cout << "SESSION_NEWWRAPPER_INIT\n";
        }
        newDestructor(newStorage);
      }
      if (mode == L"session-inspect") {
        inspect_object("ve-wrapper", veWrapper.get(), module, 0x1000);
        std::unordered_set<std::uintptr_t> visited;
        find_vtable_graph("ve-wrapper", veWrapper.get(), module, 0x1000, 3, visited);
      }
      const long timelineId = focusedTimelineEditorId(veWrapper.get());
      std::cout << "FOCUSED_TIMELINE id=" << timelineId << '\n';
      OpaqueShared timeline;
      timelineEditor(veWrapper.get(), &timeline, timelineId);
      std::cout << "TIMELINE_EDITOR ok=" << (timeline ? "true" : "false") << '\n';
      if (mode == L"session-inspect" && timeline) {
        inspect_object("timeline", timeline.get(), module, 0xbb0);
        std::unordered_set<std::uintptr_t> visited;
        find_vtable_graph("timeline", timeline.get(), module, 0xbb0, 3, visited);
      }
    }

    bool assigned = false;
    std::function<void(OpaqueShared)> mutation = [&](OpaqueShared current) {
      if (!current) return;
      draftCopyAssign(current.get(), parsed.get());
      assigned = true;
    };
    OpaqueShared current;
    draftTransaction(session.get(), &current, &mutation, 0);
    std::string roundTrip;
    const bool serialized = current && serializeDraft(current, roundTrip);
    std::cout << "DRAFT_TRANSACTION assigned=" << (assigned ? "true" : "false")
              << " current=" << (current ? "true" : "false")
              << " serialized=" << (serialized ? "true" : "false")
              << " bytes=" << roundTrip.size() << '\n';

    current.reset();
    session.reset();
    serverShutdown(server);
    config.reset();
    destructor(bootstrapStorage);
    return assigned && serialized ? 0 : 81;
  }

  std::cerr << "UNKNOWN_MODE\n";
  return 73;
}
