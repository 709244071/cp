/*
 Navicat Premium Dump SQL

 Source Server         : 127.0.0.1
 Source Server Type    : MySQL
 Source Server Version : 50744 (5.7.44-log)
 Source Host           : localhost:3306
 Source Schema         : cursor

 Target Server Type    : MySQL
 Target Server Version : 50744 (5.7.44-log)
 File Encoding         : 65001

 Date: 22/11/2025 15:44:53
*/

SET NAMES utf8mb4;
SET FOREIGN_KEY_CHECKS = 0;

-- ----------------------------
-- Table structure for cursor_conversation_usage
-- ----------------------------
DROP TABLE IF EXISTS `cursor_conversation_usage`;
CREATE TABLE `cursor_conversation_usage`  (
  `id` bigint(20) NOT NULL COMMENT '主键ID',
  `user_key` varchar(128) CHARACTER SET utf8mb4 COLLATE utf8mb4_general_ci NOT NULL COMMENT '用户唯一标识',
  `conversation_date` date NOT NULL COMMENT '会话日期（每日重置）',
  `conversation_count` int(11) NOT NULL DEFAULT 0 COMMENT '当日调用次数',
  `create_time` datetime NOT NULL DEFAULT CURRENT_TIMESTAMP COMMENT '创建时间',
  `update_time` datetime NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP COMMENT '更新时间',
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE INDEX `uk_user_date`(`user_key`, `conversation_date`) USING BTREE
) ENGINE = InnoDB CHARACTER SET = utf8mb4 COLLATE = utf8mb4_general_ci COMMENT = '每日对话次数使用记录' ROW_FORMAT = DYNAMIC;

-- ----------------------------
-- Records of cursor_conversation_usage
-- ----------------------------
INSERT INTO `cursor_conversation_usage` VALUES (743747742613509, 'BSTXpRaEiuugqeXaELm7', '2025-11-21', 99, '2025-11-21 16:57:21', '2025-11-22 11:03:44');
INSERT INTO `cursor_conversation_usage` VALUES (743747742613510, 'BSTXpRaEiuugqeXaELm7', '2025-11-22', 100, '2025-11-22 16:57:21', '2025-11-22 11:47:53');

SET FOREIGN_KEY_CHECKS = 1;
