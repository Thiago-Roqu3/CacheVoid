Add-Type -AssemblyName System.Security
$buffer = [IO.MemoryStream]::new()
[Console]::OpenStandardInput().CopyTo($buffer)
$bytes = $buffer.ToArray()
$n = [int]$env:TRTWEAKS_INPUT
if ($n -le 0 -or $n -ge $bytes.Length) { throw 'length' }
$content = [Security.Cryptography.Pkcs.ContentInfo]::new([byte[]]$bytes[0..($n-1)])
$cms = [Security.Cryptography.Pkcs.SignedCms]::new($content,$true)
$cms.Decode([byte[]]$bytes[$n..($bytes.Length-1)])
if (!$cms.Detached -or $cms.SignerInfos.Count -ne 1) { throw 'CMS' }
$signer = $cms.SignerInfos[0]
if ($signer.DigestAlgorithm.Value -ne '2.16.840.1.101.3.4.2.1') { throw 'SHA256' }
$cms.CheckSignature($true)
$cert = $signer.Certificate
if (!$cert -or $cert.NotBefore -gt (Get-Date) -or $cert.NotAfter -lt (Get-Date)) { throw 'certificate' }
$hash = [Security.Cryptography.SHA256]::Create().ComputeHash($cert.RawData)
[Console]::Write([BitConverter]::ToString($hash).Replace('-',''))
