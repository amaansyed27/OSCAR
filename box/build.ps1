# Builds the OSCAR Box image: a root filesystem tarball for WSL2 (and, later, a container).
#   powershell -File box/build.ps1 [-Arch amd64|arm64]
# Needs Docker with buildx only to build; people using OSCAR never need Docker.
# Output: box/out/oscar-box-<arch>.tar.gz and its .sha256.
param([ValidateSet("amd64", "arm64")][string]$Arch = "amd64")
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$out = Join-Path $here "out"
New-Item -ItemType Directory -Force $out | Out-Null
$tar = Join-Path $out "oscar-box-$Arch.tar"
docker buildx build --platform "linux/$Arch" --output "type=tar,dest=$tar" $here
if ($LASTEXITCODE -ne 0) { throw "The box image did not build." }
# Gzip it (WSL imports .tar.gz directly), with a fixed name and time inside the gzip header.
docker run --rm -v "${out}:/out" debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0 `
  sh -c "gzip -n -6 -f /out/oscar-box-$Arch.tar"
if ($LASTEXITCODE -ne 0) { throw "Could not compress the image." }
$gz = "$tar.gz"
$sha = (Get-FileHash -Algorithm SHA256 $gz).Hash.ToLower()
Set-Content -Encoding ascii "$gz.sha256" "$sha  oscar-box-$Arch.tar.gz"
"{0}  {1:N0} MB" -f $gz, ((Get-Item $gz).Length / 1MB)
