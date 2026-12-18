export type ArcBody = {
  offset: number;
  velocity: number;
};

export type BellState = {
  angle: number;
  angularVelocity: number;
  clapperAngle: number;
  clapperAngularVelocity: number;
  leftArc: ArcBody;
  rightArc: ArcBody;
};

export type BellGeometry = {
  halfWidth: number;
  edgeDepth: number;
  leftGap: number;
  rightGap: number;
};

export type BellHits = {
  leftArcSpeed: number;
  rightArcSpeed: number;
  clapperSpeed: number;
};

export const bellConstants = {
  gravity: 9.81,
  bellLength: 1,
  clapperLength: 0.6,
  airDamping: 0.8,
  hingeDamping: 0.6,
  clapperFreedom: 0.12,
  clapperRestitution: 0.4,
  clapperMassRatio: 0.15,
  arcStiffness: 400,
  arcDamping: 8,
  arcMassRatio: 0.6,
  arcRestitution: 0.55,
  maxAngle: 0.26,
  maxAngularVelocity: 1.6,
};

export function restingBell(): BellState {
  return {
    angle: 0,
    angularVelocity: 0,
    clapperAngle: 0,
    clapperAngularVelocity: 0,
    leftArc: {
      offset: 0,
      velocity: 0,
    },
    rightArc: {
      offset: 0,
      velocity: 0,
    },
  };
}

export function stepBell(bell: BellState, geometry: BellGeometry, seconds: number): BellHits {
  const hits: BellHits = {
    leftArcSpeed: 0,
    rightArcSpeed: 0,
    clapperSpeed: 0,
  };

  swingPendulums(bell, seconds);
  hits.clapperSpeed = collideClapper(bell);
  moveArc(bell.leftArc, seconds);
  moveArc(bell.rightArc, seconds);
  hits.leftArcSpeed = collideArc(bell, geometry, "left", seconds);
  hits.rightArcSpeed = collideArc(bell, geometry, "right", seconds);
  limitBell(bell);

  return hits;
}

export function pushBell(bell: BellState, pointerVelocity: number, leverArm: number, grip: number) {
  const surfaceVelocity = -bell.angularVelocity * leverArm * Math.cos(bell.angle);
  const relativeVelocity = pointerVelocity - surfaceVelocity;
  bell.angularVelocity -= (grip * relativeVelocity) / leverArm;
  limitBell(bell);
}

export function isBellAtRest(bell: BellState): boolean {
  const restThreshold = 0.002;
  return [
    bell.angle,
    bell.angularVelocity,
    bell.clapperAngle,
    bell.clapperAngularVelocity,
    bell.leftArc.offset / 100,
    bell.leftArc.velocity / 100,
    bell.rightArc.offset / 100,
    bell.rightArc.velocity / 100,
  ].every((value) => Math.abs(value) < restThreshold);
}

function swingPendulums(bell: BellState, seconds: number) {
  const bellAcceleration =
    -(bellConstants.gravity / bellConstants.bellLength) * Math.sin(bell.angle) -
    bellConstants.airDamping * bell.angularVelocity;
  const clapperAcceleration =
    -(bellConstants.gravity / bellConstants.clapperLength) * Math.sin(bell.clapperAngle) -
    bellConstants.hingeDamping * (bell.clapperAngularVelocity - bell.angularVelocity);

  bell.angularVelocity += bellAcceleration * seconds;
  bell.angle += bell.angularVelocity * seconds;
  bell.clapperAngularVelocity += clapperAcceleration * seconds;
  bell.clapperAngle += bell.clapperAngularVelocity * seconds;
}

function collideClapper(bell: BellState): number {
  const relativeAngle = bell.clapperAngle - bell.angle;
  if (Math.abs(relativeAngle) <= bellConstants.clapperFreedom) {
    return 0;
  }
  const wallSide = Math.sign(relativeAngle);
  const approachSpeed = wallSide * (bell.clapperAngularVelocity - bell.angularVelocity);
  bell.clapperAngle = bell.angle + wallSide * bellConstants.clapperFreedom;
  if (approachSpeed <= 0) {
    return 0;
  }
  const velocityChange = (1 + bellConstants.clapperRestitution) * approachSpeed;
  const massShare = bellConstants.clapperMassRatio / (1 + bellConstants.clapperMassRatio);
  bell.clapperAngularVelocity -= wallSide * velocityChange * (1 - massShare);
  bell.angularVelocity += wallSide * velocityChange * massShare;
  return approachSpeed;
}

function moveArc(arc: ArcBody, seconds: number) {
  const acceleration = -bellConstants.arcStiffness * arc.offset - bellConstants.arcDamping * arc.velocity;
  arc.velocity += acceleration * seconds;
  arc.offset += arc.velocity * seconds;
}

function collideArc(bell: BellState, geometry: BellGeometry, side: "left" | "right", seconds: number): number {
  const arc = side === "left" ? bell.leftArc : bell.rightArc;
  const gap = side === "left" ? geometry.leftGap : geometry.rightGap;
  const edgeX = side === "left" ? -geometry.halfWidth : geometry.halfWidth;
  const outward = side === "left" ? -1 : 1;
  const sine = Math.sin(bell.angle);
  const cosine = Math.cos(bell.angle);

  const rotatedEdgeX = edgeX * cosine - geometry.edgeDepth * sine;
  const edgeTravel = outward * (rotatedEdgeX - edgeX);
  const penetration = edgeTravel - (gap + arc.offset);
  if (penetration <= 0) {
    return 0;
  }

  const leverArm = outward * (-edgeX * sine - geometry.edgeDepth * cosine);
  if (Math.abs(leverArm) < 1e-6) {
    return 0;
  }
  arc.offset += penetration;
  const springPush = bellConstants.arcMassRatio * bellConstants.arcStiffness * arc.offset * seconds;
  const edgeVelocity = bell.angularVelocity * leverArm - springPush;
  bell.angularVelocity = edgeVelocity / leverArm;
  const approachSpeed = edgeVelocity - arc.velocity;
  if (approachSpeed <= 0) {
    return 0;
  }

  const impulse = (1 + bellConstants.arcRestitution) * approachSpeed / (1 + 1 / bellConstants.arcMassRatio);
  arc.velocity += impulse / bellConstants.arcMassRatio;
  bell.angularVelocity = (edgeVelocity - impulse) / leverArm;
  return approachSpeed;
}

function limitBell(bell: BellState) {
  const clamp = (value: number, limit: number) => Math.max(-limit, Math.min(limit, value));
  bell.angle = clamp(bell.angle, bellConstants.maxAngle);
  bell.angularVelocity = clamp(bell.angularVelocity, bellConstants.maxAngularVelocity);
}
