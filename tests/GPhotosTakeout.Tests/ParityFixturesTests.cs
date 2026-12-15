using System.Security.Cryptography;
using System.Text.Json;
using GPhotosTakeout.Core.Albums;
using GPhotosTakeout.Core.Models;
using GPhotosTakeout.Core.Pipeline;
using Xunit;

namespace GPhotosTakeout.Tests;

public class ParityFixturesTests : IDisposable
{
    private readonly string _sandbox = Path.Combine(Path.GetTempPath(), "gphparity_" + Guid.NewGuid().ToString("N"));

    public ParityFixturesTests() => Directory.CreateDirectory(_sandbox);

    public static IEnumerable<object[]> CaseIds()
    {
        var casesRoot = FindParityCasesRoot();
        foreach (var dir in Directory.GetDirectories(casesRoot).OrderBy(Path.GetFileName, StringComparer.Ordinal))
            yield return [Path.GetFileName(dir)];
    }

    [Fact]
    public void ParitySuite_ContainsAllExpectedCases()
    {
        var ids = CaseIds().Select(row => (string)row[0]).ToList();
        Assert.Equal(13, ids.Count);
        Assert.Contains("01-multipart-cross-archive", ids);
        Assert.Contains("13-hebrew-unicode-and-input-protection", ids);
    }

    [Theory]
    [MemberData(nameof(CaseIds))]
    public async Task ParityCase_MatchesGoldenExpected(string caseId)
    {
        var caseDir = Path.Combine(FindParityCasesRoot(), caseId);
        var expectedPath = Path.Combine(caseDir, "expected.json");
        Assert.True(File.Exists(expectedPath), $"Missing expected.json for case '{caseId}'");

        using var doc = JsonDocument.Parse(await File.ReadAllTextAsync(expectedPath));
        var root = doc.RootElement;
        Assert.Equal(1, root.GetProperty("schemaVersion").GetInt32());
        Assert.Equal(caseId, root.GetProperty("id").GetString());

        var optEl = root.GetProperty("options");
        var inputDir = Path.Combine(caseDir, "input");
        var inputZips = optEl.GetProperty("inputZips")
            .EnumerateArray()
            .Select(e => Path.Combine(inputDir, e.GetString()!))
            .ToList();

        // Snapshot input ZIP hashes before the run to assert read-only input protection.
        var hashesBefore = inputZips.ToDictionary(p => p, HashFile, StringComparer.Ordinal);

        // Place output nested two levels deep so any "../../" traversal escape is detectable inside _sandbox.
        var caseSandbox = Path.Combine(_sandbox, caseId);
        var outputDir = Path.Combine(caseSandbox, "nested", "out");
        Directory.CreateDirectory(outputDir);

        var options = new ProcessingOptions
        {
            InputZipPaths = inputZips,
            OutputDirectory = outputDir,
            OutputStructure = Enum.Parse<OutputStructure>(optEl.GetProperty("outputStructure").GetString()!),
            AlbumStrategy = Enum.Parse<AlbumStrategy>(optEl.GetProperty("albumStrategy").GetString()!),
            DuplicateHandling = Enum.Parse<DuplicateHandling>(optEl.GetProperty("duplicateHandling").GetString()!),
            FallbackTimeZone = optEl.GetProperty("fallbackTimeZone").GetString(),
            UseExifFallback = optEl.GetProperty("useExifFallback").GetBoolean(),
            DryRun = optEl.GetProperty("dryRun").GetBoolean(),
            WriteMetadata = false,
            CpuParallelism = 1,
        };

        var report = await new ProcessingPipeline(exifToolPath: null).RunAsync(options);

        // 1. Input archives must remain completely untouched.
        foreach (var (zipPath, beforeHash) in hashesBefore)
            Assert.Equal(beforeHash, HashFile(zipPath));

        // 2. No file may escape above outputDir into caseSandbox.
        var escapedFiles = Directory.EnumerateFiles(caseSandbox, "*", SearchOption.AllDirectories)
            .Where(f => !f.StartsWith(outputDir + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase))
            .ToList();
        Assert.Empty(escapedFiles);

        // 3. Report summary counts.
        var repEl = root.GetProperty("report");
        Assert.Equal(repEl.GetProperty("totalMedia").GetInt32(), report.TotalMedia);
        Assert.Equal(repEl.GetProperty("skippedNonMedia").GetInt32(), report.SkippedNonMedia);
        Assert.Equal(repEl.GetProperty("matched").GetInt32(), report.Matched);
        Assert.Equal(repEl.GetProperty("unmatched").GetInt32(), report.Unmatched);
        Assert.Equal(repEl.GetProperty("duplicates").GetInt32(), report.Duplicates);
        Assert.Equal(repEl.GetProperty("metadataWritten").GetInt32(), report.MetadataWritten);
        Assert.Equal(repEl.GetProperty("specialFolderItems").GetInt32(), report.SpecialFolderItems);
        Assert.Equal(repEl.GetProperty("errors").GetInt32(), report.Errors);
        Assert.Equal(repEl.GetProperty("dryRun").GetBoolean(), report.DryRun);

        // 4. Exact output file set and SHA-256 contents (excluding .gphotos-resume.log and, when validated structurally, albums.json).
        var albumsEl = root.GetProperty("albumsJson");
        var validateAlbumsJson = albumsEl.ValueKind != JsonValueKind.Null;

        var actualFiles = Directory.EnumerateFiles(outputDir, "*", SearchOption.AllDirectories)
            .Select(f => (Rel: Path.GetRelativePath(outputDir, f).Replace('\\', '/'), Full: f))
            .Where(x => !string.Equals(x.Rel, ".gphotos-resume.log", StringComparison.Ordinal))
            .Where(x => !(validateAlbumsJson && string.Equals(x.Rel, AlbumManifestCollector.FileName, StringComparison.Ordinal)))
            .ToDictionary(x => x.Rel, x => HashFile(x.Full), StringComparer.Ordinal);

        var expectedFiles = root.GetProperty("expectedFiles")
            .EnumerateArray()
            .ToDictionary(
                e => e.GetProperty("path").GetString()!,
                e => e.GetProperty("sha256").GetString()!,
                StringComparer.Ordinal);

        Assert.Equal(
            expectedFiles.Keys.OrderBy(k => k, StringComparer.Ordinal),
            actualFiles.Keys.OrderBy(k => k, StringComparer.Ordinal));
        foreach (var (relPath, expectedHash) in expectedFiles)
            Assert.Equal(expectedHash, actualFiles[relPath]);

        // 5. Absent paths must not exist as files or directories.
        foreach (var absentEl in root.GetProperty("absentPaths").EnumerateArray())
        {
            var rel = absentEl.GetString()!;
            var full = Path.Combine(outputDir, rel.Replace('/', Path.DirectorySeparatorChar));
            Assert.False(File.Exists(full), $"Expected file '{rel}' to be absent in case '{caseId}'");
            Assert.False(Directory.Exists(full), $"Expected directory '{rel}' to be absent in case '{caseId}'");
        }

        // 6. Per-media outcomes (sorted deterministically by sourceFolder, fileName).
        var actualOutcomes = report.Outcomes
            .OrderBy(o => o.SourceFolder, StringComparer.Ordinal)
            .ThenBy(o => o.FileName, StringComparer.Ordinal)
            .ToList();

        var expectedOutcomes = root.GetProperty("expectedOutcomes")
            .EnumerateArray()
            .OrderBy(e => e.GetProperty("sourceFolder").GetString(), StringComparer.Ordinal)
            .ThenBy(e => e.GetProperty("fileName").GetString(), StringComparer.Ordinal)
            .ToList();

        Assert.Equal(expectedOutcomes.Count, actualOutcomes.Count);
        for (var i = 0; i < expectedOutcomes.Count; i++)
        {
            var exp = expectedOutcomes[i];
            var act = actualOutcomes[i];
            Assert.Equal(exp.GetProperty("fileName").GetString(), act.FileName);
            Assert.Equal(exp.GetProperty("sourceFolder").GetString(), act.SourceFolder);
            Assert.Equal(exp.GetProperty("matched").GetBoolean(), act.Matched);
            Assert.Equal(exp.GetProperty("dateSource").GetString(), act.DateSource);
            Assert.Equal(exp.GetProperty("isDuplicate").GetBoolean(), act.IsDuplicate);
            Assert.Equal(exp.GetProperty("planned").GetBoolean(), act.Planned);
            Assert.Null(act.Error);
        }

        // 7. Structural albums.json validation when albumStrategy == JsonManifest.
        if (validateAlbumsJson)
        {
            var manifestPath = Path.Combine(outputDir, AlbumManifestCollector.FileName);
            Assert.True(File.Exists(manifestPath), $"Missing {AlbumManifestCollector.FileName} in case '{caseId}'");

            using var actualManifest = JsonDocument.Parse(await File.ReadAllTextAsync(manifestPath));
            var mRoot = actualManifest.RootElement;
            Assert.Equal(albumsEl.GetProperty("schemaVersion").GetInt32(), mRoot.GetProperty("schemaVersion").GetInt32());

            var expAlbums = albumsEl.GetProperty("albums").EnumerateArray().ToList();
            var actAlbums = mRoot.GetProperty("albums").EnumerateArray().ToList();
            Assert.Equal(expAlbums.Count, actAlbums.Count);

            for (var i = 0; i < expAlbums.Count; i++)
            {
                Assert.Equal(expAlbums[i].GetProperty("name").GetString(), actAlbums[i].GetProperty("name").GetString());
                var expFiles = expAlbums[i].GetProperty("files").EnumerateArray().ToList();
                var actFiles = actAlbums[i].GetProperty("files").EnumerateArray().ToList();
                Assert.Equal(expFiles.Count, actFiles.Count);
                for (var j = 0; j < expFiles.Count; j++)
                {
                    Assert.Equal(expFiles[j].GetProperty("fileName").GetString(), actFiles[j].GetProperty("fileName").GetString());
                    Assert.Equal(expFiles[j].GetProperty("path").GetString(), actFiles[j].GetProperty("path").GetString());
                }
            }
        }
    }

    private static string FindParityCasesRoot()
    {
        var dir = new DirectoryInfo(AppContext.BaseDirectory);
        while (dir is not null)
        {
            var candidate = Path.Combine(dir.FullName, "tests", "parity", "cases");
            if (Directory.Exists(candidate))
                return candidate;
            dir = dir.Parent;
        }
        throw new DirectoryNotFoundException("Could not locate 'tests/parity/cases' above " + AppContext.BaseDirectory);
    }

    private static string HashFile(string path)
    {
        using var stream = File.OpenRead(path);
        return Convert.ToHexString(SHA256.HashData(stream));
    }

    public void Dispose()
    {
        try { Directory.Delete(_sandbox, recursive: true); } catch { /* best effort */ }
    }
}
