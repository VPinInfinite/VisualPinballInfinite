// Visual Pinball Infinite (GPL-3.0-or-later): the graphics chip Windows gives a program, and how far
// its Direct3D 12 goes. The chip is the first DXGI lists for a graphics preference, as Direct3D takes
// it where a program names none. d3d12.dll is loaded by its name, so the program doesn't need it to
// start. Ours.

#include <stdint.h>
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_6.h>

#pragma comment(lib, "dxgi.lib")

// Windows' graphics preference for a program, as it numbers them: 0 none, 1 power saving, 2 high
// performance.
static IDXGIAdapter1 *first_adapter(int32_t preference)
{
   IDXGIFactory1 *factory = nullptr;
   if (FAILED(CreateDXGIFactory1(__uuidof(IDXGIFactory1), reinterpret_cast<void **>(&factory))))
      return nullptr;
   IDXGIAdapter1 *adapter = nullptr;
   IDXGIFactory6 *choosing = nullptr;
   if (preference != 0 && SUCCEEDED(factory->QueryInterface(__uuidof(IDXGIFactory6), reinterpret_cast<void **>(&choosing))))
   {
      const DXGI_GPU_PREFERENCE asked = preference == 1 ? DXGI_GPU_PREFERENCE_MINIMUM_POWER : DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE;
      if (FAILED(choosing->EnumAdapterByGpuPreference(0, asked, __uuidof(IDXGIAdapter1), reinterpret_cast<void **>(&adapter))))
         adapter = nullptr;
      choosing->Release();
   }
   if (adapter == nullptr && FAILED(factory->EnumAdapters1(0, &adapter)))
      adapter = nullptr;
   factory->Release();
   return adapter;
}

// The highest shader model a chip's Direct3D 12 takes, up to 6.0: 0x60, 0x51; 0 where it has no
// Direct3D 12.
static int32_t highest_shader_model(IDXGIAdapter1 *adapter)
{
   const HMODULE library = LoadLibraryExW(L"d3d12.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
   if (library == nullptr)
      return 0;
   // the library stays loaded, as the driver may still have threads of its own in it; the program
   // asking ends right after
   const auto create = reinterpret_cast<PFN_D3D12_CREATE_DEVICE>(reinterpret_cast<void *>(GetProcAddress(library, "D3D12CreateDevice")));
   ID3D12Device *device = nullptr;
   if (create == nullptr || FAILED(create(adapter, D3D_FEATURE_LEVEL_11_0, __uuidof(ID3D12Device), reinterpret_cast<void **>(&device))))
      return 0;
   // answers with the lower of the one asked about and its own highest; a Direct3D 12 from before
   // shader model 6.0 doesn't know the question
   D3D12_FEATURE_DATA_SHADER_MODEL model = { D3D_SHADER_MODEL_6_0 };
   const HRESULT answered = device->CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, &model, sizeof(model));
   device->Release();
   return SUCCEEDED(answered) ? static_cast<int32_t>(model.HighestShaderModel) : static_cast<int32_t>(D3D_SHADER_MODEL_5_1);
}

extern "C" {

// The chip for `preference`: its name into `name` (UTF-16, ended by a NUL, at most `name_len` with
// it), its highest shader model into `shader_model`. 1 where Windows lists one, else 0.
int32_t vpi_graphics_check(int32_t preference, wchar_t *name, int32_t name_len, int32_t *shader_model)
{
   IDXGIAdapter1 *const adapter = first_adapter(preference);
   if (adapter == nullptr)
      return 0;
   DXGI_ADAPTER_DESC1 desc = {};
   if (name != nullptr && name_len > 0)
   {
      name[0] = 0;
      if (SUCCEEDED(adapter->GetDesc1(&desc)))
         wcsncpy_s(name, static_cast<size_t>(name_len), desc.Description, _TRUNCATE);
   }
   if (shader_model != nullptr)
      *shader_model = highest_shader_model(adapter);
   adapter->Release();
   return 1;
}

}
