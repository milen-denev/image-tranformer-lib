# image-tranformer-lib (Rust -> C# DLL)

This crate builds a Windows DLL exposing two functions for C# interop:

- `image_to_webp(ptr, len) -> FfiBuffer`: decodes image bytes and returns WEBP bytes
- `image_shrink_to_webp(ptr, len, shrink_percent) -> FfiBuffer`: shrinks dimensions by the given percentage and returns WEBP bytes
- `free_buffer(buf)`: frees the returned buffer (call from C# when done)

## Build

```nu
# From the repo root
cargo build --release
```

The Windows *.dll will be at `target/release/image_tranformer_lib.dll`.
The Linux *.so will be at `target/release/image_tranformer_lib.so`.

## C# interop example

```csharp
using System;
using System.IO;
using System.Runtime.InteropServices;

[StructLayout(LayoutKind.Sequential)]
public struct FfiBuffer
{
    public IntPtr ptr;
    public UIntPtr len;
    public UIntPtr cap; // used only by Rust when freeing
}

internal static class Native
{
    private const string Dll = "image_tranformer_lib";

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern FfiBuffer image_to_webp(IntPtr data, UIntPtr len);

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern FfiBuffer image_shrink_to_webp(IntPtr data, UIntPtr len, float shrinkPercent);

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern void free_buffer(FfiBuffer buffer);
}

public static class ImageInterop
{
    public static byte[] ToWebp(byte[] input)
    {
        unsafe
        {
            fixed (byte* p = input)
            {
                var buf = Native.image_to_webp((IntPtr)p, (UIntPtr)input.LongLength);
                if (buf.ptr == IntPtr.Zero || buf.len == UIntPtr.Zero)
                    throw new InvalidOperationException("Conversion failed");

                try
                {
                    var managed = new byte[(int)buf.len];
                    Marshal.Copy(buf.ptr, managed, 0, (int)buf.len);
                    return managed;
                }
                finally
                {
                    Native.free_buffer(buf);
                }
            }
        }
    }

    // shrinkPercent: 0 = no change, 25 = shrink to 75% of original dimensions
    public static byte[] ShrinkToWebp(byte[] input, float shrinkPercent)
    {
        unsafe
        {
            fixed (byte* p = input)
            {
                var buf = Native.image_shrink_to_webp((IntPtr)p, (UIntPtr)input.LongLength, shrinkPercent);
                if (buf.ptr == IntPtr.Zero || buf.len == UIntPtr.Zero)
                    throw new InvalidOperationException("Resize failed");

                try
                {
                    var managed = new byte[(int)buf.len];
                    Marshal.Copy(buf.ptr, managed, 0, (int)buf.len);
                    return managed;
                }
                finally
                {
                    Native.free_buffer(buf);
                }
            }
        }
    }
}
```

Notes
- `shrinkPercent` is clamped to [0, 100]. 25 means new size is 75% of the original width/height.
- Both functions return `WEBP` bytes.
- Always call `free_buffer` on the returned buffer after copying the bytes to managed memory.
