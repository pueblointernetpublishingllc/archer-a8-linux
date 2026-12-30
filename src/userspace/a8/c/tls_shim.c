/* SPDX-License-Identifier: GPL-2.0-or-later */
/* Thin glue between a8 (Rust) and wolfSSL, so that no wolfSSL struct layout leaks into Rust.
 * GPL-2.0-or-later (wolfSSL 5.9 is GPL-3.0). */
#include <wolfssl/options.h>
#include <wolfssl/ssl.h>
#include <wolfssl/wolfcrypt/asn.h>
#include <wolfssl/wolfcrypt/asn_public.h>
#include <wolfssl/wolfcrypt/ecc.h>
#include <wolfssl/wolfcrypt/sha256.h>
#include <string.h>
#include <stdlib.h>

struct a8tls { WOLFSSL *s; int server; unsigned char pin[32]; int has_pin; };

/* RFC 7858 key pinning: the server key must hash to the pin; then the certificate chain does not matter. */
static int pin_ok(const unsigned char *der, unsigned len, const unsigned char *pin)
{
	unsigned char *spki = 0, h[32]; word32 n = 0; int ok = 0;
	if (wc_GetSubjectPubKeyInfoDerFromCert(der, len, NULL, &n) != LENGTH_ONLY_E || n > 4096 || !(spki = malloc(n))) return 0;
	if (wc_GetSubjectPubKeyInfoDerFromCert(der, len, spki, &n) >= 0 && wc_Sha256Hash(spki, n, h) == 0) ok = !memcmp(h, pin, 32);
	free(spki);
	return ok;
}
static int verify(int pre, WOLFSSL_X509_STORE_CTX *st)
{
	struct a8tls *t = st->userCtx;
	if (!t || !t->has_pin) return pre;
	return st->certs && st->totalCerts > 0 && pin_ok(st->certs[0].buffer, st->certs[0].length, t->pin);
}
void *a8_ctx_client(const unsigned char *roots, unsigned len)
{
	wolfSSL_Init();
	WOLFSSL_CTX *c = wolfSSL_CTX_new(wolfSSLv23_client_method());
	if (!c) return 0;
	wolfSSL_CTX_SetMinVersion(c, WOLFSSL_TLSV1_2);
	while (len > 4) {	/* concatenated DER certificates with 2-byte big-endian lengths in front */
		unsigned n = roots[0] << 8 | roots[1];
		if (n + 2 > len) break;
		wolfSSL_CTX_load_verify_buffer(c, roots + 2, n, WOLFSSL_FILETYPE_ASN1);
		roots += n + 2; len -= n + 2;
	}
	wolfSSL_CTX_set_verify(c, WOLFSSL_VERIFY_PEER, verify);
	return c;
}
void *a8_ctx_server(const unsigned char *cert, unsigned cn, const unsigned char *key, unsigned kn)
{
	wolfSSL_Init();
	WOLFSSL_CTX *c = wolfSSL_CTX_new(wolfSSLv23_server_method());
	if (!c) return 0;
	wolfSSL_CTX_SetMinVersion(c, WOLFSSL_TLSV1_2);
	if (wolfSSL_CTX_use_certificate_buffer(c, cert, cn, WOLFSSL_FILETYPE_ASN1) != WOLFSSL_SUCCESS ||
	    wolfSSL_CTX_use_PrivateKey_buffer(c, key, kn, WOLFSSL_FILETYPE_ASN1) != WOLFSSL_SUCCESS) { wolfSSL_CTX_free(c); return 0; }
	return c;
}
void a8_tls_free(struct a8tls *t);
struct a8tls *a8_tls_new(void *ctx, int fd, const char *name, const unsigned char *pin)
{
	struct a8tls *t = calloc(1, sizeof *t);
	if (!t) return 0;
	t->s = wolfSSL_new(ctx);
	if (!t->s) { free(t); return 0; }
	t->server = !name && !pin;
	wolfSSL_SetCertCbCtx(t->s, t);
	wolfSSL_set_fd(t->s, fd);
	if (name) {
		wolfSSL_UseSNI(t->s, WOLFSSL_SNI_HOST_NAME, name, strlen(name));
		/* It refuses names it finds odd (an address, a single word), and would then accept the certificate of anybody. */
		if (!pin && wolfSSL_check_domain_name(t->s, name) != WOLFSSL_SUCCESS) { a8_tls_free(t); return 0; }
	}
	if (pin) { memcpy(t->pin, pin, 32); t->has_pin = 1; }
	return t;
}
/* All return >=0 done/bytes, -1 wait for reading, -2 wait for writing, -3 failed or closed. */
static int res(struct a8tls *t, int r, int *err)
{
	int e = wolfSSL_get_error(t->s, r);
	if (e == WOLFSSL_ERROR_WANT_READ) return -1;
	if (e == WOLFSSL_ERROR_WANT_WRITE) return -2;
	if (err) *err = e;
	return -3;
}
int a8_tls_shake(struct a8tls *t, int *err) { int r = t->server ? wolfSSL_accept(t->s) : wolfSSL_connect(t->s); return r == WOLFSSL_SUCCESS ? 0 : res(t, r, err); }
int a8_tls_read(struct a8tls *t, void *b, int n) { int r = wolfSSL_read(t->s, b, n); return r > 0 ? r : res(t, r, 0); }
int a8_tls_write(struct a8tls *t, const void *b, int n) { int r = wolfSSL_write(t->s, b, n); return r > 0 ? r : res(t, r, 0); }
void a8_tls_free(struct a8tls *t) { if (t) { wolfSSL_free(t->s); free(t); } }

/* New P-256 key and a self-signed certificate. san = ready-made DER GeneralNames. Returns 0 if fine. */
int a8_gencert(const char *cn, const unsigned char *san, int sn, unsigned char *key, int *kn, unsigned char *cert, int *cnn)
{
	WC_RNG rng; ecc_key k; Cert *c = calloc(1, sizeof *c); int r = -1;
	if (!c || sn > (int)sizeof c->altNames) { free(c); return -1; }
	if (wc_InitRng(&rng)) { free(c); return -1; }
	if (!wc_ecc_init(&k)) {
		wc_InitCert(c);
		strncpy(c->subject.commonName, cn, sizeof c->subject.commonName - 1);
		strncpy(c->subject.org, "Archer A8 router", sizeof c->subject.org - 1);
		c->daysValid = 3650; c->sigType = CTC_SHA256wECDSA; c->selfSigned = 1;
		memcpy(c->altNames, san, sn); c->altNamesSz = sn;
		if (!wc_ecc_make_key(&rng, 32, &k) && (*kn = wc_EccKeyToDer(&k, key, *kn)) > 0) {
			int n = wc_MakeCert(c, cert, *cnn, NULL, &k, &rng);
			if (n > 0) n = wc_SignCert(c->bodySz, c->sigType, cert, *cnn, NULL, &k, &rng);
			if (n > 0) { *cnn = n; r = 0; }
		}
		wc_ecc_free(&k);
	}
	wc_FreeRng(&rng); free(c);
	return r;
}
