#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <string>
#include <vector>

namespace {

LONG WINAPI reportException(EXCEPTION_POINTERS* info) {
  std::fprintf(stderr, "EXCEPTION code=%08lX address=%p\n",
               info->ExceptionRecord->ExceptionCode,
               info->ExceptionRecord->ExceptionAddress);
  void* frames[48]{};
  const USHORT count = CaptureStackBackTrace(0, 48, frames, nullptr);
  for (USHORT i = 0; i < count; ++i) {
    HMODULE module = nullptr;
    if (GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                             GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                           reinterpret_cast<LPCWSTR>(frames[i]), &module)) {
      wchar_t path[MAX_PATH]{};
      GetModuleFileNameW(module, path, MAX_PATH);
      const auto offset = reinterpret_cast<std::uintptr_t>(frames[i]) -
                          reinterpret_cast<std::uintptr_t>(module);
      std::fwprintf(stderr, L"STACK %u %ls+0x%llX\n", i, path,
                    static_cast<unsigned long long>(offset));
    } else {
      std::fprintf(stderr, "STACK %u %p\n", i, frames[i]);
    }
  }
  return EXCEPTION_CONTINUE_SEARCH;
}

template <typename T>
T resolve(HMODULE module, const char* name) {
  auto* address = GetProcAddress(module, name);
  if (!address) {
    std::fprintf(stderr, "SYMBOL_MISSING %s error=%lu\n", name, GetLastError());
    return nullptr;
  }
  return reinterpret_cast<T>(address);
}

std::string readFile(const std::filesystem::path& path) {
  std::ifstream stream(path, std::ios::binary);
  return {std::istreambuf_iterator<char>(stream), std::istreambuf_iterator<char>()};
}

}  // namespace

int wmain(int argc, wchar_t** argv) {
  std::setvbuf(stdout, nullptr, _IONBF, 0);
  std::setvbuf(stderr, nullptr, _IONBF, 0);
  AddVectoredExceptionHandler(1, reportException);
  if (argc < 3) {
    std::fprintf(stderr, "usage: capcut-qml-probe.exe <capcut-app-dir> <qml-file>\n");
    return 2;
  }

  const std::filesystem::path appDir(argv[1]);
  const std::filesystem::path qmlPath(argv[2]);
  const std::string qml = readFile(qmlPath);
  if (qml.empty()) {
    std::fprintf(stderr, "QML_READ_FAILED\n");
    return 3;
  }

  SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_USER_DIRS);
  AddDllDirectory(appDir.c_str());
  SetCurrentDirectoryW(appDir.c_str());

  HMODULE core = LoadLibraryW((appDir / L"Qt6Core.dll").c_str());
  if (!core) {
    std::fprintf(stderr, "QT_CORE_LOAD_FAILED error=%lu\n", GetLastError());
    return 4;
  }

  using ProcessEvents = void(__fastcall*)(int);
  using ByteArrayCtor = void*(__fastcall*)(void*, const char*, std::intptr_t);
  using ByteArrayDtor = void(__fastcall*)(void*);
  using UrlCtor = void*(__fastcall*)(void*);
  using UrlDtor = void(__fastcall*)(void*);

  const auto processEvents = resolve<ProcessEvents>(core, "?processEvents@QCoreApplication@@SAXV?$QFlags@W4ProcessEventsFlag@QEventLoop@@@@@Z");
  const auto byteArrayCtor = resolve<ByteArrayCtor>(core, "??0QByteArray@@QEAA@PEBD_J@Z");
  const auto byteArrayDtor = resolve<ByteArrayDtor>(core, "??1QByteArray@@QEAA@XZ");
  const auto urlCtor = resolve<UrlCtor>(core, "??0QUrl@@QEAA@XZ");
  const auto urlDtor = resolve<UrlDtor>(core, "??1QUrl@@QEAA@XZ");
  if (!processEvents || !byteArrayCtor || !byteArrayDtor || !urlCtor || !urlDtor) {
    return 5;
  }

  HMODULE gui = LoadLibraryW((appDir / L"Qt6Gui.dll").c_str());
  if (!gui) {
    std::fprintf(stderr, "QT_GUI_LOAD_FAILED error=%lu\n", GetLastError());
    return 5;
  }
  using GuiCtor = void*(__fastcall*)(void*, int*, char**, int);
  using GuiDtor = void(__fastcall*)(void*);
  const auto guiCtor = resolve<GuiCtor>(gui, "??0QGuiApplication@@QEAA@AEAHPEAPEADH@Z");
  const auto guiDtor = resolve<GuiDtor>(gui, "??1QGuiApplication@@UEAA@XZ");
  if (!guiCtor || !guiDtor) {
    return 5;
  }

  alignas(16) unsigned char coreStorage[512]{};
  int qtArgc = 1;
  char processName[] = "capcut-qml-probe";
  char* qtArgv[] = {processName, nullptr};
  guiCtor(coreStorage, &qtArgc, qtArgv, 0);
  std::fprintf(stdout, "QT_GUI_CREATED\n");

  HMODULE creator = LoadLibraryW((appDir / L"VECreator.dll").c_str());
  if (!creator) {
    std::fprintf(stderr, "VECREATOR_LOAD_FAILED error=%lu\n", GetLastError());
    guiDtor(coreStorage);
    return 6;
  }
  using RegisterExport = void(__fastcall*)();
  const auto registerExport = resolve<RegisterExport>(creator, "?qml_register_types_Export@@YAXXZ");
  if (!registerExport) {
    guiDtor(coreStorage);
    return 7;
  }
  registerExport();
  std::fprintf(stdout, "EXPORT_QML_REGISTERED\n");
  if (argc >= 4 && std::wcscmp(argv[3], L"noengine") == 0) {
    for (int i = 0; i < 100; ++i) {
      processEvents(0);
      Sleep(10);
    }
    std::fprintf(stdout, "NOENGINE_WAIT_RETURNED\n");
    guiDtor(coreStorage);
    return 0;
  }

  HMODULE qmlModule = LoadLibraryW((appDir / L"Qt6Qml.dll").c_str());
  if (!qmlModule) {
    std::fprintf(stderr, "QT_QML_LOAD_FAILED error=%lu\n", GetLastError());
    guiDtor(coreStorage);
    return 8;
  }

  using EngineCtor = void*(__fastcall*)(void*, void*);
  using EngineDtor = void(__fastcall*)(void*);
  using LoadData = void(__fastcall*)(void*, const void*, const void*);
  const auto engineCtor = resolve<EngineCtor>(qmlModule, "??0QQmlApplicationEngine@@QEAA@PEAVQObject@@@Z");
  const auto engineDtor = resolve<EngineDtor>(qmlModule, "??1QQmlApplicationEngine@@UEAA@XZ");
  const auto loadData = resolve<LoadData>(qmlModule, "?loadData@QQmlApplicationEngine@@QEAAXAEBVQByteArray@@AEBVQUrl@@@Z");
  if (!engineCtor || !engineDtor || !loadData) {
    guiDtor(coreStorage);
    return 9;
  }

  alignas(16) unsigned char engineStorage[1024]{};
  alignas(16) unsigned char byteArrayStorage[128]{};
  alignas(16) unsigned char urlStorage[128]{};
  byteArrayCtor(byteArrayStorage, qml.data(), static_cast<std::intptr_t>(qml.size()));
  urlCtor(urlStorage);
  engineCtor(engineStorage, nullptr);
  std::fprintf(stdout, "QML_ENGINE_CREATED\n");
  loadData(engineStorage, byteArrayStorage, urlStorage);
  for (int i = 0; i < 20; ++i) {
    processEvents(0);
    Sleep(10);
  }
  std::fprintf(stdout, "QML_LOAD_RETURNED\n");

  engineDtor(engineStorage);
  urlDtor(urlStorage);
  byteArrayDtor(byteArrayStorage);
  guiDtor(coreStorage);
  return 0;
}
