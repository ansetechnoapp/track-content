#include <windows.h>
#include <cstdio>
#include <cstdint>
#include <cstring>
#include <string>

struct SharedLike {
  void* ptr;
  void* control;
};

using CreateIntFn = void (__fastcall *)(SharedLike* out, int value);
using CreateOptionsFn = void (__fastcall *)(SharedLike* out, const void* options);

static void dump_bytes(const char* label, const void* p, size_t n) {
  std::printf("%s", label);
  const auto* b = static_cast<const unsigned char*>(p);
  for (size_t i = 0; i < n; ++i) std::printf(" %02x", b[i]);
  std::printf("\n");
}

static void dump_vtable(void* object, std::uintptr_t moduleBase) {
  if (!object) return;
  auto** vtable = *reinterpret_cast<void***>(object);
  std::printf("OBJECT=%p VTABLE=%p\n", object, vtable);
  for (int i = 0; i < 40; ++i) {
    auto address = reinterpret_cast<std::uintptr_t>(vtable[i]);
    std::printf("VT[%02d]=%p RVA=0x%llx\n", i, vtable[i], static_cast<unsigned long long>(address - moduleBase));
    if (i >= 4) break;
  }
}

int main(int argc, char** argv) {
  if (argc < 2) {
    std::fprintf(stderr, "usage: lyra-cli-probe.exe <capcut-app-dir>\n");
    return 2;
  }
  SetDllDirectoryA(argv[1]);
  const std::string dllPath = std::string(argv[1]) + "\\lyra_cli_client.dll";
  HMODULE dll = LoadLibraryA(dllPath.c_str());
  if (!dll) {
    std::fprintf(stderr, "LOAD_FAIL error=%lu\n", GetLastError());
    return 3;
  }
  auto createInt = reinterpret_cast<CreateIntFn>(GetProcAddress(dll, "?Create@Client@lyra_cli@@SA?AV?$shared_ptr@VClient@lyra_cli@@@std@@J@Z"));
  auto createOptions = reinterpret_cast<CreateOptionsFn>(GetProcAddress(dll, "?Create@Client@lyra_cli@@SA?AV?$shared_ptr@VClient@lyra_cli@@@std@@AEBUCreateOptions@12@@Z"));
  std::printf("CREATE_INT=%p CREATE_OPTIONS=%p\n", reinterpret_cast<void*>(createInt), reinterpret_cast<void*>(createOptions));
  if (createInt) {
    SharedLike result{};
    createInt(&result, 0);
    std::printf("CREATE_INT_RESULT ptr=%p control=%p\n", result.ptr, result.control);
    if (result.ptr) {
      dump_vtable(result.ptr, reinterpret_cast<std::uintptr_t>(dll));
      dump_bytes("OBJECT_BYTES", result.ptr, 128);
    }
  }
  FreeLibrary(dll);
  return 0;
}
