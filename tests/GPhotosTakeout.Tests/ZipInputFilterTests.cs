using GPhotosTakeout.Core.IO;
using Xunit;

namespace GPhotosTakeout.Tests;

public class ZipInputFilterTests : IDisposable
{
    private readonly string _dir = Path.Combine(Path.GetTempPath(), "gphzip_" + Guid.NewGuid().ToString("N"));

    public ZipInputFilterTests() => Directory.CreateDirectory(_dir);

    [Fact]
    public void Split_KeepsZipsAnyCase_AndRejectsEverythingElse()
    {
        var r = ZipInputFilter.Split([@"C:\a\takeout-1.zip", @"C:\a\TAKEOUT-2.ZIP", @"C:\a\notes.txt", @"C:\a\photo.jpg", @"C:\a\x.zip.bak"]);

        Assert.Equal([@"C:\a\takeout-1.zip", @"C:\a\TAKEOUT-2.ZIP"], r.Zips);
        Assert.Equal([@"C:\a\notes.txt", @"C:\a\photo.jpg", @"C:\a\x.zip.bak"], r.Rejected);
    }

    [Fact]
    public void Split_Empty_ReturnsNothing()
    {
        var r = ZipInputFilter.Split([]);
        Assert.Empty(r.Zips);
        Assert.Empty(r.Rejected);
    }

    [Fact]
    public void Expand_Null_ThrowsArgumentNullException()
    {
        Assert.Throws<ArgumentNullException>(() => ZipInputFilter.Expand(null!));
    }

    [Fact]
    public void Expand_Empty_ReturnsNothing()
    {
        var r = ZipInputFilter.Expand([]);
        Assert.Empty(r.Zips);
        Assert.Empty(r.Rejected);
    }

    [Fact]
    public void Expand_NullAndWhitespaceEntries_AreSkipped()
    {
        var zip = CreateFile("valid.zip");

        var r = ZipInputFilter.Expand([null!, "", "   ", "\t", zip]);

        var single = Assert.Single(r.Zips);
        Assert.Equal(zip, single);
        Assert.Empty(r.Rejected);
    }

    [Fact]
    public void Expand_Folder_DiscoversZipsRecursively_SortedOrdinalIgnoreCase()
    {
        var folder = Path.Combine(_dir, "drop");
        var bZip = CreateFile("drop/B.zip");
        var aZip = CreateFile("drop/a.ZIP");
        var sub2Zip = CreateFile("drop/sub2/z.zip");
        var sub1NestedZip = CreateFile("drop/sub1/nested/m.Zip");
        var sub1AlphaZip = CreateFile("drop/sub1/alpha.zip");

        var r = ZipInputFilter.Expand([folder]);

        Assert.Equal([aZip, bZip, sub1AlphaZip, sub1NestedZip, sub2Zip], r.Zips);
        Assert.Empty(r.Rejected);
    }

    [Fact]
    public void Expand_Folder_IgnoresNonZipFilesSilently()
    {
        var folder = Path.Combine(_dir, "with-noise");
        var zip = CreateFile("with-noise/takeout.zip");
        CreateFile("with-noise/notes.txt");
        CreateFile("with-noise/photo.jpg");
        CreateFile("with-noise/x.zip.bak");
        CreateFile("with-noise/nested/readme.md");

        var r = ZipInputFilter.Expand([folder]);

        var single = Assert.Single(r.Zips);
        Assert.Equal(zip, single);
        Assert.Empty(r.Rejected);
    }

    [Fact]
    public void Expand_EmptyAndNonZipOnlyFolders_AreReportedInRejected()
    {
        var emptyFolder = CreateDirectory("empty-folder");
        var nonZipFolder = Path.Combine(_dir, "non-zip-folder");
        CreateFile("non-zip-folder/notes.txt");
        CreateFile("non-zip-folder/nested/photo.jpg");

        var r = ZipInputFilter.Expand([emptyFolder, nonZipFolder]);

        Assert.Empty(r.Zips);
        Assert.Equal([emptyFolder, nonZipFolder], r.Rejected);
    }

    [Fact]
    public void Expand_DirectNonZipFiles_AreReportedInRejected()
    {
        var notes = CreateFile("notes.txt");
        var photo = CreateFile("photo.jpg");
        var bak = CreateFile("takeout.zip.bak");
        var missing = Path.Combine(_dir, "does-not-exist.txt");

        var r = ZipInputFilter.Expand([notes, photo, bak, missing]);

        Assert.Empty(r.Zips);
        Assert.Equal([notes, photo, bak, missing], r.Rejected);
    }

    [Fact]
    public void Expand_MixedFilesAndFolders_ExpandsZipsAndRejectsInvalid()
    {
        var directZip = CreateFile("direct.ZIP");
        var directTxt = CreateFile("direct.txt");
        var validFolder = Path.Combine(_dir, "valid-folder");
        var inner1 = CreateFile("valid-folder/part1.zip");
        var inner2 = CreateFile("valid-folder/sub/part2.ZIP");
        CreateFile("valid-folder/ignored.txt");
        var emptyFolder = CreateDirectory("empty-folder");
        var nonZipFolder = Path.Combine(_dir, "only-txt");
        CreateFile("only-txt/readme.txt");

        var r = ZipInputFilter.Expand([directZip, directTxt, validFolder, emptyFolder, nonZipFolder]);

        Assert.Equal([directZip, inner1, inner2], r.Zips);
        Assert.Equal([directTxt, emptyFolder, nonZipFolder], r.Rejected);
    }

    [Fact]
    public void Expand_OverlappingZipAndParentFolder_AddsZipOnceWithoutRejectingFolder()
    {
        var folder = Path.Combine(_dir, "overlap");
        var zipA = CreateFile("overlap/a.zip");

        var zipFirst = ZipInputFilter.Expand([zipA, folder]);
        Assert.Equal(zipA, Assert.Single(zipFirst.Zips));
        Assert.Empty(zipFirst.Rejected);

        var folderFirst = ZipInputFilter.Expand([folder, zipA]);
        Assert.Equal(zipA, Assert.Single(folderFirst.Zips));
        Assert.Empty(folderFirst.Rejected);
    }

    [Fact]
    public void Expand_DuplicateZipPaths_DeduplicatesOsAware()
    {
        var zip = CreateFile("dup/Takeout.zip");

        var exactDup = ZipInputFilter.Expand([zip, zip]);
        Assert.Equal(zip, Assert.Single(exactDup.Zips));
        Assert.Empty(exactDup.Rejected);

        var altCase = Path.Combine(_dir, "dup", "takeout.ZIP");
        var caseDup = ZipInputFilter.Expand([zip, altCase]);
        Assert.Empty(caseDup.Rejected);

        if (OperatingSystem.IsWindows())
        {
            Assert.Equal(zip, Assert.Single(caseDup.Zips));
        }
        else
        {
            Assert.Equal([zip, altCase], caseDup.Zips);
        }
    }

    [Fact]
    public void Expand_HiddenFilesAndDirectories_AreSkippedOnWindows()
    {
        if (!OperatingSystem.IsWindows())
        {
            return;
        }

        var folder = Path.Combine(_dir, "with-hidden");
        var visibleZip = CreateFile("with-hidden/visible.zip");
        var hiddenZip = CreateFile("with-hidden/hidden.zip");
        File.SetAttributes(hiddenZip, File.GetAttributes(hiddenZip) | FileAttributes.Hidden);

        var hiddenDir = Path.Combine(folder, "hidden-sub");
        CreateFile("with-hidden/hidden-sub/inside-hidden.zip");
        File.SetAttributes(hiddenDir, File.GetAttributes(hiddenDir) | FileAttributes.Hidden);

        var onlyHiddenFolder = Path.Combine(_dir, "only-hidden");
        var onlyHiddenZip = CreateFile("only-hidden/secret.zip");
        File.SetAttributes(onlyHiddenZip, File.GetAttributes(onlyHiddenZip) | FileAttributes.Hidden);

        var r = ZipInputFilter.Expand([folder, onlyHiddenFolder]);

        Assert.Equal(visibleZip, Assert.Single(r.Zips));
        Assert.Equal(onlyHiddenFolder, Assert.Single(r.Rejected));
    }

    [Fact]
    public void DisplayName_Null_ThrowsArgumentNullException()
    {
        Assert.Throws<ArgumentNullException>(() => ZipInputFilter.DisplayName(null!));
    }

    [Fact]
    public void DisplayName_Empty_ReturnsEmpty()
    {
        Assert.Equal(string.Empty, ZipInputFilter.DisplayName(string.Empty));
    }

    [Theory]
    [InlineData("/a/notes.txt", "notes.txt")]
    [InlineData("/a/EmptyFolder", "EmptyFolder")]
    [InlineData("/a/EmptyFolder/", "EmptyFolder")]
    [InlineData("/", "/")]
    public void DisplayName_ForwardSlashPathsAndRoot_ReturnsExpectedName(string path, string expected)
    {
        Assert.Equal(expected, ZipInputFilter.DisplayName(path));
    }

    [Theory]
    [InlineData(@"C:\a\notes.txt", "notes.txt")]
    [InlineData(@"C:\a\EmptyFolder", "EmptyFolder")]
    [InlineData(@"C:\a\EmptyFolder\", "EmptyFolder")]
    [InlineData("C:/a/EmptyFolder", "EmptyFolder")]
    [InlineData("C:/a/EmptyFolder/", "EmptyFolder")]
    [InlineData(@"C:\", @"C:\")]
    public void DisplayName_WindowsPathsAndDriveRoot_ReturnsExpectedName(string path, string expected)
    {
        if (!OperatingSystem.IsWindows())
        {
            return;
        }

        Assert.Equal(expected, ZipInputFilter.DisplayName(path));
    }

    private string CreateDirectory(string relativePath)
    {
        var full = Path.Combine(_dir, relativePath.Replace('/', Path.DirectorySeparatorChar));
        Directory.CreateDirectory(full);
        return full;
    }

    private string CreateFile(string relativePath)
    {
        var full = Path.Combine(_dir, relativePath.Replace('/', Path.DirectorySeparatorChar));
        var parent = Path.GetDirectoryName(full);
        if (!string.IsNullOrEmpty(parent))
        {
            Directory.CreateDirectory(parent);
        }
        File.WriteAllBytes(full, []);
        return full;
    }

    public void Dispose()
    {
        try { Directory.Delete(_dir, recursive: true); } catch { /* ignore */ }
    }
}
