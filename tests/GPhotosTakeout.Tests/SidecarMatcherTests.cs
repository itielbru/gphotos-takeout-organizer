using GPhotosTakeout.Core.Matching;
using GPhotosTakeout.Core.Models;
using Xunit;

namespace GPhotosTakeout.Tests;

public class SidecarMatcherTests
{
    private static TakeoutEntry Entry(string path, string archive = "takeout-001.zip") =>
        new() { Path = path, ArchiveId = archive, Length = 1000 };

    private readonly SidecarMatcher _matcher = new();

    [Fact]
    public void Match_ExactSupplementalMetadata()
    {
        var entries = new[]
        {
            Entry("Takeout/Google Photos/Photos from 2023/IMG_1234.jpg"),
            Entry("Takeout/Google Photos/Photos from 2023/IMG_1234.jpg.supplemental-metadata.json"),
        };

        var result = Assert.Single(_matcher.Match(entries));
        Assert.True(result.IsMatched);
        Assert.Equal(MatchKind.Exact, result.Kind);
    }

    [Fact]
    public void Match_TruncatedSidecar_Issue353()
    {
        var entries = new[]
        {
            Entry("a/IMG_1234.jpg"),
            Entry("a/IMG_1234.jpg.supplem.json"),
        };

        var result = Assert.Single(_matcher.Match(entries));
        Assert.True(result.IsMatched);
    }

    [Fact]
    public void Match_CrossFolder_MediaInAlbumSidecarInYearFolder()
    {
        // The whole point of global indexing: media and sidecar live in different folders.
        var entries = new[]
        {
            Entry("Takeout/Google Photos/Trip to Eilat/IMG_1234.jpg"),
            Entry("Takeout/Google Photos/Photos from 2023/IMG_1234.jpg.supplemental-metadata.json"),
        };

        var media = Assert.Single(_matcher.Match(entries), r => r.Media.FileName == "IMG_1234.jpg");
        Assert.True(media.IsMatched);
    }

    [Fact]
    public void Match_SplitAcrossArchives()
    {
        var entries = new[]
        {
            Entry("a/IMG_1234.jpg", archive: "takeout-001.zip"),
            Entry("a/IMG_1234.jpg.supplemental-metadata.json", archive: "takeout-002.zip"),
        };

        var result = Assert.Single(_matcher.Match(entries));
        Assert.True(result.IsMatched);
    }

    [Fact]
    public void Match_EditedVariant_SharesSidecar()
    {
        var entries = new[]
        {
            Entry("a/IMG_1234.jpg"),
            Entry("a/IMG_1234-edited.jpg"),
            Entry("a/IMG_1234.jpg.supplemental-metadata.json"),
        };

        var results = _matcher.Match(entries);
        Assert.All(results, r => Assert.True(r.IsMatched));
        Assert.Equal(2, results.Count); // two media, one sidecar excluded
    }

    [Fact]
    public void Match_MotionPhotoVideo_InheritsFromSibling()
    {
        // The .MP video half ships without its own JSON and inherits from the .jpg sibling.
        var entries = new[]
        {
            Entry("a/IMG_1234.jpg"),
            Entry("a/IMG_1234.MP"),
            Entry("a/IMG_1234.jpg.supplemental-metadata.json"),
        };

        var results = _matcher.Match(entries);
        var video = Assert.Single(results, r => r.Media.FileName == "IMG_1234.MP");
        Assert.Equal(MatchKind.SiblingInherited, video.Kind);
        Assert.NotNull(video.Sidecar);
    }

    [Fact]
    public void Match_NoSidecar_ReportsUnmatched()
    {
        var entries = new[] { Entry("a/IMG_9999.jpg") };

        var result = Assert.Single(_matcher.Match(entries));
        Assert.False(result.IsMatched);
        Assert.Equal(MatchKind.Unmatched, result.Kind);
    }

    [Fact]
    public void Match_SidecarsAreExcludedFromResults()
    {
        var entries = new[]
        {
            Entry("a/IMG_1234.jpg"),
            Entry("a/IMG_1234.jpg.supplemental-metadata.json"),
        };

        Assert.All(_matcher.Match(entries), r => Assert.False(r.Media.IsSidecar));
    }

    private static TakeoutEntry Sized(string path, long length, string archive = "takeout-001.zip") =>
        new() { Path = path, ArchiveId = archive, Length = length };

    private string? SidecarOf(TakeoutEntry[] entries, string media) =>
        Assert.Single(_matcher.Match(entries), r => r.Media.Path == media).Sidecar?.Path;

    [Fact]
    public void Match_SameNameInTwoFolders_KeepsEachOwnSidecar()
    {
        var entries = new[]
        {
            Sized("2019/IMG_1.jpg", 10),
            Sized("2019/IMG_1.jpg.supplemental-metadata.json", 1),
            Sized("2023/IMG_1.jpg", 20),
            Sized("2023/IMG_1.jpg.supplemental-metadata.json", 1),
        };

        Assert.Equal("2019/IMG_1.jpg.supplemental-metadata.json", SidecarOf(entries, "2019/IMG_1.jpg"));
        Assert.Equal("2023/IMG_1.jpg.supplemental-metadata.json", SidecarOf(entries, "2023/IMG_1.jpg"));
    }

    [Theory]
    [InlineData("a/A.jpg.supplemental-metadata(1).json")]
    [InlineData("a/A.jpg.supplem(1).json")]
    [InlineData("a/A.jpg(1).json")]
    public void Match_NumberedDuplicate_UsesNumberedSidecar(string numbered)
    {
        var entries = new[]
        {
            Sized("a/A.jpg", 10),
            Sized("a/A.jpg.supplemental-metadata.json", 1),
            Sized("a/A(1).jpg", 20),
            Sized("a/A(1).MP4", 30),
            Sized(numbered, 1),
        };

        Assert.Equal(numbered, SidecarOf(entries, "a/A(1).jpg"));
        Assert.Equal(numbered, SidecarOf(entries, "a/A(1).MP4"));
        Assert.Equal("a/A.jpg.supplemental-metadata.json", SidecarOf(entries, "a/A.jpg"));

        var photo = Assert.Single(_matcher.Match(entries), r => r.Media.Path == "a/A(1).jpg");
        var video = Assert.Single(_matcher.Match(entries), r => r.Media.Path == "a/A(1).MP4");
        Assert.NotEqual(MatchKind.SiblingInherited, photo.Kind);
        Assert.Equal(MatchKind.SiblingInherited, video.Kind);
    }

    [Fact]
    public void Match_NumberedDuplicateWithoutSidecar_DoesNotBorrow()
    {
        var entries = new[]
        {
            Sized("a/A.jpg", 10),
            Sized("a/A.jpg.supplemental-metadata.json", 1),
            Sized("a/A(1).jpg", 20),
        };

        Assert.Null(SidecarOf(entries, "a/A(1).jpg"));
    }

    [Fact]
    public void Match_SameStemDifferentExtension_PrefersOwnSidecar()
    {
        var entries = new[]
        {
            Sized("a/B.jpg", 10),
            Sized("a/B.jpg.supplemental-metadata.json", 1),
            Sized("a/B.png", 20),
            Sized("a/B.png.supplemental-metadata.json", 1),
        };

        Assert.Equal("a/B.png.supplemental-metadata.json", SidecarOf(entries, "a/B.png"));
    }

    [Fact]
    public void Match_AlbumCopy_BorrowsFromFolderHoldingTheSamePhoto()
    {
        var entries = new[]
        {
            Sized("2019/IMG_1.jpg", 10),
            Sized("2019/IMG_1.jpg.json", 1),
            Sized("2023/IMG_1.jpg", 20),
            Sized("2023/IMG_1.jpg.json", 1),
            Sized("Trip/IMG_1.jpg", 20),
        };

        Assert.Equal("2023/IMG_1.jpg.json", SidecarOf(entries, "Trip/IMG_1.jpg"));
    }

    [Fact]
    public void Match_DifferentPhotoInAnotherFolder_IsNotBorrowed()
    {
        var entries = new[]
        {
            Sized("2019/IMG_1.jpg", 10),
            Sized("2019/IMG_1.jpg.json", 1),
            Sized("Trip/IMG_1.jpg", 20),
        };

        Assert.Null(SidecarOf(entries, "Trip/IMG_1.jpg"));
    }

    [Fact]
    public void Match_AmbiguousCrossFolderSidecars_StayUnmatched()
    {
        var entries = new[]
        {
            Sized("2019/IMG_1.jpg.json", 1),
            Sized("2023/IMG_1.jpg.json", 1),
            Sized("Trip/IMG_1.jpg", 20),
        };

        Assert.Null(SidecarOf(entries, "Trip/IMG_1.jpg"));
    }
}
