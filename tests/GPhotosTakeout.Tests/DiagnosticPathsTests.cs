using System.Diagnostics;
using GPhotosTakeout.Cli;
using Xunit;

namespace GPhotosTakeout.Tests;

public sealed class DiagnosticPathsTests : IDisposable
{
    private readonly DirectoryInfo _dir = Directory.CreateTempSubdirectory("gphotos-paths-");

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void RejectsInputAsReportOrLog(bool report)
    {
        var input = Path.Combine(_dir.FullName, "takeout.zip");
        File.WriteAllText(input, "original");
        var alias = Path.Combine(_dir.FullName, ".", "takeout.zip");
        Assert.Throws<IOException>(() => DiagnosticPaths.Validate([input], _dir.FullName,
            report ? alias : null, report ? null : alias));
        Assert.Equal("original", File.ReadAllText(input));
    }

    [Fact]
    public void DetectsExistingHardLinkAndAllowsDistinctFileOfSameSize()
    {
        var original = Path.Combine(_dir.FullName, "takeout.zip");
        var alias = Path.Combine(_dir.FullName, "report.json");
        File.WriteAllText(original, "original");
        var command = OperatingSystem.IsWindows() ? new ProcessStartInfo("fsutil.exe")
            { ArgumentList = { "hardlink", "create", alias, original } }
            : new ProcessStartInfo("ln") { ArgumentList = { original, alias } };
        using var create = Process.Start(command)!;
        create.WaitForExit();
        Assert.Equal(0, create.ExitCode);

        Assert.Throws<IOException>(() => DiagnosticPaths.Validate([original], _dir.FullName, alias, null));
        File.Delete(alias);
        File.WriteAllText(alias, "original");
        DiagnosticPaths.Validate([original], _dir.FullName, alias, null);
    }

    [Theory]
    [InlineData(".gphotos-resume.log")]
    [InlineData("albums.json")]
    public void RejectsReservedOrSharedDiagnosticPathsBeforeCreation(string name)
    {
        var reserved = Path.Combine(_dir.FullName, name);
        Assert.Throws<IOException>(() => DiagnosticPaths.Validate([], _dir.FullName, reserved, null));
        var report = Path.Combine(_dir.FullName, "report.json");
        Assert.Throws<IOException>(() => DiagnosticPaths.Validate([], _dir.FullName, report, report));
        Assert.False(File.Exists(reserved));
    }

    public void Dispose() => _dir.Delete(recursive: true);
}
