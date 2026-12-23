---
name: storage-uploads
description: Secure object storage and file uploads - private buckets, presigned URLs, content sniffing, size limits, image re-encoding and EXIF stripping, tenant prefixes, separate content domain, deletion and quotas. Read before adding uploads, buckets, downloads or user-generated media.
metadata:
  kind: guardrail
  pack: security
---

# Storage and Uploads Guardrail

## Purpose & Scope

Uploads are an input channel, a storage system and a content-distribution surface at once. Risks include code execution, stored XSS through SVG or HTML, decompression bombs, public bucket leaks, privacy leaks in image metadata, and abuse of storage cost.

## Applies When

Any file upload, avatar, import, export, attachment, bucket, MinIO or S3-compatible service, or user media shown to others.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-08.1 | Buckets are private by default, listing is disabled, public ACLs are denied, and access uses short-lived presigned URLs (15 minutes or less) or authenticated streaming | C |
| SEC-08.2 | Presigned uploads constrain content type and content length range; the server validates content by magic bytes, not by extension or client header | H |
| SEC-08.3 | Images are re-encoded, dimension-limited and stripped of EXIF (including GPS); SVG and HTML uploads are rejected or sanitized; archives and Office files are treated as untrusted | H |
| SEC-08.4 | Object keys are random and namespaced by tenant (`tenants/{id}/...`); user-supplied names never form paths and no personal data is in keys | H |
| SEC-08.5 | User content is served from a separate cookieless domain with `nosniff`, `Content-Disposition: attachment` for non-images and a sandboxing CSP | M |
| SEC-08.6 | Bucket CORS lists exact origins; policies require TLS and server-side encryption; versioning and lifecycle rules match retention policy | M |
| SEC-08.7 | Deleting a record deletes its objects (job with retry and orphan sweep); account deletion includes storage | H |
| SEC-08.8 | Per-tenant and per-plan quotas and upload rate limits protect cost; antivirus scanning runs where files are shared between users | M |
| SEC-08.9 | Self-hosted object storage (MinIO) is not exposed directly to the internet; credentials are per application and rotated | H |

## Detection

- Grep upload handlers and storage config: `rg -n "Storage::|putObject|createPresigned|multer|formidable|busboy|upload"`.
- Bucket policy and ACL inspection with the provider CLI; anonymous request to a known object key and to the bucket root.
- Upload tests with an HTML file renamed `.png`, an SVG with script, a 50-megapixel image and a path-like filename.

## Fix Recipes

- Presigned POST with `content-length-range` and `Content-Type` conditions; then a server job validates, re-encodes with an image library and moves the object to its final key.
- Laravel: private disk, `Storage::temporaryUrl`, validation `mimetypes` plus a magic-byte check, Intervention Image or `libvips` for re-encoding.
- Serve media through a CDN or proxy on `usercontent.<domain>` with strict headers.
- Orphan sweeper: scheduled job comparing object listings against database references.

## Verification

- Anonymous GET of a private object returns 403.
- Malicious fixtures are rejected or neutralized; image output contains no EXIF.
- Deleting a user removes their objects (test counts objects before and after).

## Anti-Patterns & Traps

- Trusting `Content-Type` and file extension.
- Public buckets with "unguessable" names.
- Serving uploads from the application origin with cookies.
- Keeping uploaded originals with GPS metadata.

## Remediation Prompt

`prompts/remediation/18-storage-uploads.md`
