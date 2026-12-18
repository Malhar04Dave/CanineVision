class UserProfile {
  final String id;
  final String email;
  final String username;
  final String role;
  final int trustScore;

  UserProfile({
    required this.id,
    required this.email,
    required this.username,
    required this.role,
    required this.trustScore,
  });

  factory UserProfile.fromJson(Map<String, dynamic> json) {
    return UserProfile(
      id: json['id'],
      email: json['email'],
      username: json['username'],
      role: json['role'],
      trustScore: json['trust_score'] ?? 0,
    );
  }

  bool get isTrustedOrAdmin => role == 'trusted' || role == 'admin';
}

class NearbySighting {
  final String sightingId;
  final String dogId;
  final String? dogName;
  final double lat;
  final double lon;
  final double distanceMeters;
  final DateTime recordedAt;
  final bool anomalyFlag;

  NearbySighting({
    required this.sightingId,
    required this.dogId,
    this.dogName,
    required this.lat,
    required this.lon,
    required this.distanceMeters,
    required this.recordedAt,
    required this.anomalyFlag,
  });

  factory NearbySighting.fromJson(Map<String, dynamic> json) {
    return NearbySighting(
      sightingId: json['sighting_id'],
      dogId: json['dog_id'],
      dogName: json['dog_name'],
      lat: (json['lat'] as num).toDouble(),
      lon: (json['lon'] as num).toDouble(),
      distanceMeters: (json['distance_meters'] as num).toDouble(),
      recordedAt: DateTime.parse(json['recorded_at']),
      anomalyFlag: json['anomaly_flag'] ?? false,
    );
  }
}

class FeedingZone {
  final String id;
  final String name;
  final double lat;
  final double lon;
  final double? distanceMeters;

  FeedingZone({
    required this.id,
    required this.name,
    required this.lat,
    required this.lon,
    this.distanceMeters,
  });

  factory FeedingZone.fromJson(Map<String, dynamic> json) {
    return FeedingZone(
      id: json['id'],
      name: json['name'],
      lat: (json['lat'] as num).toDouble(),
      lon: (json['lon'] as num).toDouble(),
      distanceMeters: (json['distance_meters'] as num?)?.toDouble(),
    );
  }
}

class SightingUploadResult {
  final String sightingId;
  final String dogId;
  final bool isNewDog;
  final double? similarityScore;
  final bool anomalyFlag;
  final String? anomalyReason;

  SightingUploadResult({
    required this.sightingId,
    required this.dogId,
    required this.isNewDog,
    this.similarityScore,
    required this.anomalyFlag,
    this.anomalyReason,
  });

  factory SightingUploadResult.fromJson(Map<String, dynamic> json) {
    return SightingUploadResult(
      sightingId: json['sighting_id'],
      dogId: json['dog_id'],
      isNewDog: json['is_new_dog'] ?? false,
      similarityScore: (json['similarity_score'] as num?)?.toDouble(),
      anomalyFlag: json['anomaly_flag'] ?? false,
      anomalyReason: json['anomaly_reason'],
    );
  }
}
