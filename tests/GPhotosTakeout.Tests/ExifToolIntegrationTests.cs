using System.Diagnostics;
using System.IO.Compression;
using System.Text.Json;
using GPhotosTakeout.App.Services;
using System.Text;
using GPhotosTakeout.Core.Models;
using GPhotosTakeout.Core.Pipeline;
using Xunit;

namespace GPhotosTakeout.Tests;

/// <summary>
/// Exercises the real ExifTool write path. Windows CI installs the pinned tool when needed.
/// Local runs can set GPHOTOS_TEST_EXIFTOOL or use the app's installed copy.
/// </summary>
public class ExifToolIntegrationTests : IDisposable
{
    private readonly string _dir = Path.Combine(Path.GetTempPath(), "gphexif_" + Guid.NewGuid().ToString("N"));

    // A tiny valid 16x16 JPEG so ExifTool has a real container to write EXIF into.
    private const string TinyJpegBase64 =
        "/9j/4AAQSkZJRgABAQEAYABgAAD/2wBDAAMCAgMCAgMDAwMEAwMEBQgFBQQEBQoHBwYIDAoMDAsKCwsNDhIQDQ4RDgsLEBYQERMUFRUVDA8XGBYUGBIUFRT/" +
        "2wBDAQMEBAUEBQkFBQkUDQsNFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBQUFBT/wAARCAAQABADASIAAhEBAxEB/8QA" +
        "HwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkK" +
        "FhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXG" +
        "x8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAEC" +
        "AxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOE" +
        "hYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwD1Wiiivwc/" +
        "rU//2Q==";

    public ExifToolIntegrationTests() => Directory.CreateDirectory(_dir);

    private static async Task<string?> FindExifToolAsync()
    {
        if (Environment.GetEnvironmentVariable("GPHOTOS_TEST_EXIFTOOL") is { Length: > 0 } configured)
            return configured;

        // The App's in-app installer target (same place the App and CLI probe first).
        var installed = Path.Combine(
            Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "GPhotosTakeout", "Tools", "exiftool.exe");
        if (File.Exists(installed))
            return installed;

        // Walk up from the test output to the repo root and look in src/.../Tools.
        var dir = AppContext.BaseDirectory;
        for (var i = 0; i < 8 && dir is not null; i++)
        {
            var candidate = Path.Combine(dir, "src", "GPhotosTakeout.App", "Tools", "exiftool.exe");
            if (File.Exists(candidate))
                return candidate;
            dir = Directory.GetParent(dir)?.FullName;
        }
        if (Environment.GetEnvironmentVariable("GITHUB_ACTIONS") == "true")
        {
            if (OperatingSystem.IsWindows())
                return await ExifToolInstaller.InstallAsync(progress: null);
            throw new InvalidOperationException("Set GPHOTOS_TEST_EXIFTOOL to run the required integration tests.");
        }
        return null;
    }

    [Fact]
    public async Task WritesDateTimeGpsAndDescription_IntoRealJpeg()
    {
        var exifTool = await FindExifToolAsync();
        if (exifTool is null)
            return; // optional for local development

        var jpeg = Convert.FromBase64String(TinyJpegBase64);
        var zipPath = Path.Combine(_dir, "takeout-001.zip");
        using (var zip = ZipFile.Open(zipPath, ZipArchiveMode.Create))
        {
            Add(zip, "Takeout/Google Photos/Photos from 2021/IMG_0001.jpg", jpeg);
            Add(zip, "Takeout/Google Photos/Photos from 2021/IMG_0001.jpg.supplemental-metadata.json",
                Encoding.UTF8.GetBytes(
                    "{\"photoTakenTime\":{\"timestamp\":\"1625356800\"},\"description\":\"חוף תל אביב\\nLine 2\\\\end\"," +
                    "\"geoData\":{\"latitude\":32.0853,\"longitude\":34.7818,\"altitude\":12.0}}"));
        }

        var options = new ProcessingOptions
        {
            InputZipPaths = new[] { zipPath },
            OutputDirectory = Path.Combine(_dir, "out"),
            WriteMetadata = true,
            CpuParallelism = 1,
        };

        var report = await new ProcessingPipeline(exifTool).RunAsync(options);

        Assert.Equal(0, report.Errors);
        Assert.Equal(1, report.MetadataWritten);

        var outFile = Directory.EnumerateFiles(options.OutputDirectory, "IMG_0001.jpg", SearchOption.AllDirectories)
            .Single();
        using var read = Process.Start(new ProcessStartInfo(exifTool)
        {
            UseShellExecute = false,
            RedirectStandardOutput = true,
            StandardOutputEncoding = Encoding.UTF8,
            ArgumentList = { "-j", "-n", "-DateTimeOriginal", "-OffsetTimeOriginal", "-GPSLatitude",
                "-GPSLongitude", "-XMP-dc:Description", outFile },
        })!;
        var stdout = await read.StandardOutput.ReadToEndAsync();
        await read.WaitForExitAsync();
        Assert.Equal(0, read.ExitCode);
        using var json = JsonDocument.Parse(stdout);
        var fields = json.RootElement[0];
        Assert.Equal("2021:07:04 03:00:00", fields.GetProperty("DateTimeOriginal").GetString());
        Assert.Equal("+03:00", fields.GetProperty("OffsetTimeOriginal").GetString());
        Assert.Equal(32.0853, fields.GetProperty("GPSLatitude").GetDouble(), 5);
        Assert.Equal(34.7818, fields.GetProperty("GPSLongitude").GetDouble(), 5);
        Assert.Equal("חוף תל אביב\nLine 2\\end", fields.GetProperty("Description").GetString());

        // This fixture is a single-scan JPEG. Compare from Start of Scan through End of Image.
        var scan = jpeg.AsSpan().IndexOf(new byte[] { 0xff, 0xda });
        Assert.True(scan >= 0);
        Assert.True(File.ReadAllBytes(outFile).AsSpan().EndsWith(jpeg.AsSpan(scan)));
    }

    [Fact]
    public async Task AlbumDuplicate_CopiedAfterMetadataWritten()
    {
        // Regression: the dedup owner published its path before ExifTool wrote to it, so
        // a waiting album duplicate (Duplicate strategy, or Shortcut falling back to a
        // hardlink — ExifTool's -overwrite_original rewrites via temp+rename, which
        // detaches a hardlink) copied the untagged file. Several identical album copies
        // widen the race window so the pre-fix behaviour shows up reliably.
        var exifTool = await FindExifToolAsync();
        if (exifTool is null)
            return;

        var jpeg = Convert.FromBase64String(TinyJpegBase64);
        var sidecar = Encoding.UTF8.GetBytes("{\"photoTakenTime\":{\"timestamp\":\"1625356800\"}}");
        var zipPath = Path.Combine(_dir, "takeout-001.zip");
        using (var zip = ZipFile.Open(zipPath, ZipArchiveMode.Create))
        {
            Add(zip, "Takeout/Google Photos/Photos from 2021/IMG_0001.jpg", jpeg);
            Add(zip, "Takeout/Google Photos/Photos from 2021/IMG_0001.jpg.json", sidecar);
            for (var i = 0; i < 6; i++)
            {
                Add(zip, $"Takeout/Google Photos/Album {i}/IMG_0001.jpg", jpeg);
                Add(zip, $"Takeout/Google Photos/Album {i}/IMG_0001.jpg.json", sidecar);
            }
        }

        var output = Path.Combine(_dir, "out");
        var report = await new ProcessingPipeline(exifTool).RunAsync(new ProcessingOptions
        {
            InputZipPaths = new[] { zipPath },
            OutputDirectory = output,
            AlbumStrategy = AlbumStrategy.Duplicate,
            WriteMetadata = true,
            CpuParallelism = 4,
        });

        Assert.Equal(0, report.Errors);
        Assert.Equal(6, report.Duplicates);

        var canonical = new FileInfo(Directory.EnumerateFiles(
            Path.Combine(output, OutputPathBuilder.AllPhotos), "IMG_0001.jpg", SearchOption.AllDirectories).Single());
        Assert.True(canonical.Length > jpeg.Length, "canonical must carry metadata");
        var copies = Directory.GetFiles(Path.Combine(output, "Albums"), "IMG_0001.jpg", SearchOption.AllDirectories);
        Assert.Equal(6, copies.Length);
        var taggedBytes = File.ReadAllBytes(canonical.FullName);
        Assert.All(copies, copy => Assert.Equal(taggedBytes, File.ReadAllBytes(copy)));
    }

    [Fact]
    public async Task FailedWriteIsReportedPerFileAndWorkerProcessesNextFile()
    {
        var tool = await FindExifToolAsync();
        if (tool is null) return;
        var input = Path.Combine(_dir, "photos.zip");
        var jpeg = Convert.FromBase64String(TinyJpegBase64);
        using (var zip = ZipFile.Open(input, ZipArchiveMode.Create))
        {
            foreach (var name in new[] { "wrong.png", "valid.jpg" })
            {
                Add(zip, "Photos from 2021/" + name, jpeg);
                Add(zip, "Photos from 2021/" + name + ".json", "{\"description\":\"caption\"}"u8.ToArray());
            }
        }
        var output = Path.Combine(_dir, "out");
        var report = await new ProcessingPipeline(tool).RunAsync(new ProcessingOptions
        {
            InputZipPaths = [input], OutputDirectory = output, DuplicateHandling = DuplicateHandling.KeepAll,
            CpuParallelism = 1, ExifToolParallelism = 1,
        });

        Assert.Equal(1, report.Errors);
        Assert.Equal(1, report.MetadataWritten);
        var failed = Assert.Single(report.Outcomes, item => item.FileName == "wrong.png");
        Assert.NotNull(failed.Error);
        Assert.False(failed.MetadataWritten);
        Assert.Equal(jpeg, File.ReadAllBytes(failed.DestinationPath!));
        Assert.DoesNotContain("wrong.png", File.ReadAllText(Path.Combine(output, ResumeJournal.FileName)));
        Assert.True(Assert.Single(report.Outcomes, item => item.FileName == "valid.jpg").MetadataWritten);
    }

    private static void Add(ZipArchive zip, string path, byte[] bytes)
    {
        var e = zip.CreateEntry(path);
        using var s = e.Open();
        s.Write(bytes);
    }

    public void Dispose()
    {
        try { Directory.Delete(_dir, recursive: true); } catch { /* ignore */ }
    }
}
