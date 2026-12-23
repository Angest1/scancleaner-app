// Hook messages are English by default. PINGELO_LANG=es switches them to Spanish.
export const t = (en, es) => (/^es/i.test(process.env.PINGELO_LANG || '') ? es : en);
