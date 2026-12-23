import { rules as globalRules } from './global.mjs';
import { rules as uiFundamentalsRules } from './ui-fundamentals.mjs';
import { rules as uiMotionRules } from './ui-motion.mjs';
import { rules as uiAntiSlopRules } from './ui-anti-slop.mjs';
import { rules as securityRules } from './security.mjs';
import { rules as legalPrivacyRules } from './legal-privacy.mjs';
import { rules as opsDevopsRules } from './ops-devops.mjs';
import { rules as testingRules } from './testing.mjs';
import { rules as growthRules } from './growth.mjs';
import { rules as integrationsRules } from './integrations.mjs';
import { rules as mobileDesktopRules } from './mobile-desktop.mjs';
import { rules as memoryRules } from './memory.mjs';

export const MODULE_REGISTRY = {
  'global.mjs': globalRules,
  'ui-fundamentals.mjs': uiFundamentalsRules,
  'ui-motion.mjs': uiMotionRules,
  'ui-anti-slop.mjs': uiAntiSlopRules,
  'security.mjs': securityRules,
  'legal-privacy.mjs': legalPrivacyRules,
  'ops-devops.mjs': opsDevopsRules,
  'testing.mjs': testingRules,
  'growth.mjs': growthRules,
  'integrations.mjs': integrationsRules,
  'mobile-desktop.mjs': mobileDesktopRules,
  'memory.mjs': memoryRules,
};

export function getAllRules() {
  return Object.values(MODULE_REGISTRY).flat();
}

export function getRulesByModules(moduleNames = []) {
  const out = [];
  const seen = new Set();
  for (const name of moduleNames) {
    for (const rule of MODULE_REGISTRY[name] || []) {
      if (!seen.has(rule.id)) {
        seen.add(rule.id);
        out.push(rule);
      }
    }
  }
  return out;
}

export function getAllStaticRuleIds() {
  return new Set(getAllRules().map((r) => r.id));
}
